// Prints the purego bindings of the Go files that the lines of the standard input name, as a JSON array: for each call
// bind("<symbol>", &<variable>) of a file, the symbol, the file and the line of the call, and the parameter and result types of the
// function type with which a var declaration of the files declares the variable. A type is an object: a name of the language or
// of an imported package (`name`), a pointer (`pointer` with the type of its element), a struct (`struct` with its fields) or
// another type (`other`), each with its text. A named type that a type declaration of the files declares is replaced by its
// definition. go/parser reads the files. scripts/check-host-files.mjs runs it for the binding audit of the Linux layer of the Go
// language host library (docs/spec/hosts.md#linux-state). The paths come from the standard input because go run takes every .go
// argument as a file of the program.
//
// With -literals it prints each string literal of the files instead, as the symbol with its file and line. The audit reads the
// test support of the hosts this way: a symbol that it binds is a string literal, whether a call of bind, purego.RegisterLibFunc
// or purego.Dlsym holds it or a table of symbols that a loop binds.
//
//	go run scripts/purego-bindings.go [-literals] < paths
package main

import (
	"encoding/json"
	"fmt"
	"go/ast"
	"go/parser"
	"go/token"
	"go/types"
	"io"
	"os"
	"slices"
	"strconv"
	"strings"
)

type field struct {
	Name string  `json:"name"`
	Type *goType `json:"type"`
}

type goType struct {
	Kind   string  `json:"kind"`
	Text   string  `json:"text"`
	Name   string  `json:"name,omitempty"`
	Elem   *goType `json:"elem,omitempty"`
	Fields []field `json:"fields,omitempty"`
}

type binding struct {
	Symbol   string    `json:"symbol"`
	Variable string    `json:"variable"`
	File     string    `json:"file"`
	Line     int       `json:"line"`
	Params   []*goType `json:"params"`
	Results  []*goType `json:"results"`
}

// typeDeclarations are the type declarations of the files by name.
type typeDeclarations map[string]ast.Expr

// describe writes a type with each named type of the files replaced by its definition; seen holds the names that enclose it.
func (declared typeDeclarations) describe(expr ast.Expr, seen []string) (*goType, error) {
	switch node := expr.(type) {
	case *ast.Ident:
		definition, found := declared[node.Name]
		if !found {
			return &goType{Kind: "name", Text: node.Name, Name: node.Name}, nil
		}
		if slices.Contains(seen, node.Name) {
			return nil, fmt.Errorf("the type %s refers to itself", node.Name)
		}
		return declared.describe(definition, append(seen, node.Name))
	case *ast.SelectorExpr:
		text := types.ExprString(node)
		return &goType{Kind: "name", Text: text, Name: text}, nil
	case *ast.ParenExpr:
		return declared.describe(node.X, seen)
	case *ast.StarExpr:
		elem, err := declared.describe(node.X, seen)
		if err != nil {
			return nil, err
		}
		return &goType{Kind: "pointer", Text: "*" + elem.Text, Elem: elem}, nil
	case *ast.StructType:
		described := &goType{Kind: "struct", Fields: []field{}}
		texts := []string{}
		for _, each := range node.Fields.List {
			fieldType, err := declared.describe(each.Type, seen)
			if err != nil {
				return nil, err
			}
			names := []string{}
			for _, name := range each.Names {
				names = append(names, name.Name)
			}
			if len(names) == 0 {
				names = []string{fieldType.Text}
			}
			for _, name := range names {
				described.Fields = append(described.Fields, field{Name: name, Type: fieldType})
				texts = append(texts, name+" "+fieldType.Text)
			}
		}
		described.Text = "struct{" + strings.Join(texts, "; ") + "}"
		return described, nil
	default:
		return &goType{Kind: "other", Text: types.ExprString(expr)}, nil
	}
}

// list writes the type of each name of a parameter or result list; a field without a name is one value.
func (declared typeDeclarations) list(fields *ast.FieldList) ([]*goType, error) {
	described := []*goType{}
	if fields == nil {
		return described, nil
	}
	for _, each := range fields.List {
		fieldType, err := declared.describe(each.Type, nil)
		if err != nil {
			return nil, err
		}
		for range max(len(each.Names), 1) {
			described = append(described, fieldType)
		}
	}
	return described, nil
}

// literals returns each string literal of the files as a binding with its text as the symbol, its file and its line.
func literals(fset *token.FileSet, files []*ast.File) ([]binding, []string) {
	bindings := []binding{}
	failures := []string{}
	for _, file := range files {
		ast.Inspect(file, func(node ast.Node) bool {
			literal, ok := node.(*ast.BasicLit)
			if !ok || literal.Kind != token.STRING {
				return true
			}
			position := fset.Position(literal.Pos())
			text, err := strconv.Unquote(literal.Value)
			if err != nil {
				failures = append(failures, fmt.Sprintf("%s:%d: %v", position.Filename, position.Line, err))
				return true
			}
			bindings = append(bindings, binding{Symbol: text, File: position.Filename, Line: position.Line, Params: []*goType{}, Results: []*goType{}})
			return true
		})
	}
	return bindings, failures
}

func main() {
	literalsOnly := false
	switch {
	case len(os.Args) == 2 && os.Args[1] == "-literals":
		literalsOnly = true
	case len(os.Args) > 1:
		fmt.Fprintf(os.Stderr, "purego-bindings takes no argument but -literals, and received %q\n", os.Args[1:])
		os.Exit(1)
	}
	input, err := io.ReadAll(os.Stdin)
	if err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
	fset := token.NewFileSet()
	files := []*ast.File{}
	variables := map[string]ast.Expr{}
	declared := typeDeclarations{}
	for _, path := range strings.Fields(string(input)) {
		file, err := parser.ParseFile(fset, path, nil, 0)
		if err != nil {
			fmt.Fprintln(os.Stderr, err)
			os.Exit(1)
		}
		files = append(files, file)
		for _, decl := range file.Decls {
			gen, ok := decl.(*ast.GenDecl)
			if !ok {
				continue
			}
			for _, spec := range gen.Specs {
				switch spec := spec.(type) {
				case *ast.ValueSpec:
					for _, name := range spec.Names {
						if spec.Type != nil {
							variables[name.Name] = spec.Type
						}
					}
				case *ast.TypeSpec:
					declared[spec.Name.Name] = spec.Type
				}
			}
		}
	}
	if literalsOnly {
		bindings, failures := literals(fset, files)
		finish(bindings, failures)
		return
	}
	bindings := []binding{}
	failures := []string{}
	for _, file := range files {
		ast.Inspect(file, func(node ast.Node) bool {
			call, ok := node.(*ast.CallExpr)
			if !ok {
				return true
			}
			if name, ok := call.Fun.(*ast.Ident); !ok || name.Name != "bind" {
				return true
			}
			position := fset.Position(call.Pos())
			at := fmt.Sprintf("%s:%d", position.Filename, position.Line)
			if len(call.Args) != 2 {
				failures = append(failures, at+": bind takes a symbol and the address of a variable")
				return true
			}
			literal, isLiteral := call.Args[0].(*ast.BasicLit)
			address, isAddress := call.Args[1].(*ast.UnaryExpr)
			if !isLiteral || literal.Kind != token.STRING || !isAddress || address.Op != token.AND {
				failures = append(failures, at+": bind takes a string literal and the address of a variable")
				return true
			}
			variable, ok := address.X.(*ast.Ident)
			if !ok {
				failures = append(failures, at+": bind takes the address of a variable of the package")
				return true
			}
			symbol, err := strconv.Unquote(literal.Value)
			if err != nil {
				failures = append(failures, fmt.Sprintf("%s: %v", at, err))
				return true
			}
			variableType := variables[variable.Name]
			if name, ok := variableType.(*ast.Ident); ok && declared[name.Name] != nil {
				variableType = declared[name.Name]
			}
			function, ok := variableType.(*ast.FuncType)
			if !ok {
				failures = append(failures, fmt.Sprintf("%s: the variable %s of %s has no function type in a var declaration of the files", at, variable.Name, symbol))
				return true
			}
			params, err := declared.list(function.Params)
			var results []*goType
			if err == nil {
				results, err = declared.list(function.Results)
			}
			if err != nil {
				failures = append(failures, fmt.Sprintf("%s: %v", at, err))
				return true
			}
			bindings = append(bindings, binding{Symbol: symbol, Variable: variable.Name, File: position.Filename, Line: position.Line, Params: params, Results: results})
			return true
		})
	}
	finish(bindings, failures)
}

// finish prints the failures and ends the program with an error when there are any, and otherwise prints the bindings.
func finish(bindings []binding, failures []string) {
	if len(failures) > 0 {
		fmt.Fprintln(os.Stderr, strings.Join(failures, "\n"))
		os.Exit(1)
	}
	if err := json.NewEncoder(os.Stdout).Encode(bindings); err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
}
