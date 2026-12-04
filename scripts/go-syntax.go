// Prints the syntax facts of Go sources as a JSON array, for the component check (scripts/check-components.mjs). The standard input
// is a JSON array of objects {file, text}; the output holds one object for each of them, in their order: the file, and either the
// error of go/parser that refused the text or these facts, each with its 1-based line:
//
//	imports: each import, with its path and its name (empty without one, "." for a dot import, "_" for a blank import).
//	selectors: each selector X.Name whose X is an identifier, with X, Name and the top-level declaration that holds it.
//
// go/parser reads the files, so the comments and the literals hold no facts.
//
//	go run scripts/go-syntax.go < sources.json
package main

import (
	"encoding/json"
	"fmt"
	"go/ast"
	"go/parser"
	"go/token"
	"io"
	"os"
	"strconv"
)

type source struct {
	File string `json:"file"`
	Text string `json:"text"`
}

type importFact struct {
	Line int    `json:"line"`
	Path string `json:"path"`
	Name string `json:"name"`
}

type selectorFact struct {
	Line  int    `json:"line"`
	Where string `json:"where"`
	X     string `json:"x"`
	Name  string `json:"name"`
}

type facts struct {
	File      string         `json:"file"`
	Error     string         `json:"error,omitempty"`
	Imports   []importFact   `json:"imports"`
	Selectors []selectorFact `json:"selectors"`
}

// declarationName is the name of a top-level declaration: the function or method, or the first name of a type, constant or variable
// declaration.
func declarationName(decl ast.Decl) string {
	switch decl := decl.(type) {
	case *ast.FuncDecl:
		return decl.Name.Name
	case *ast.GenDecl:
		for _, spec := range decl.Specs {
			switch spec := spec.(type) {
			case *ast.TypeSpec:
				return spec.Name.Name
			case *ast.ValueSpec:
				return spec.Names[0].Name
			}
		}
	}
	return "<file>"
}

func read(src source) facts {
	result := facts{File: src.File, Imports: []importFact{}, Selectors: []selectorFact{}}
	fset := token.NewFileSet()
	file, err := parser.ParseFile(fset, src.File, src.Text, parser.SkipObjectResolution)
	if err != nil {
		result.Error = err.Error()
		return result
	}
	for _, spec := range file.Imports {
		path, err := strconv.Unquote(spec.Path.Value)
		if err != nil {
			result.Error = fmt.Sprintf("%s: the import path %s is no string: %v", fset.Position(spec.Pos()), spec.Path.Value, err)
			return result
		}
		name := ""
		if spec.Name != nil {
			name = spec.Name.Name
		}
		result.Imports = append(result.Imports, importFact{Line: fset.Position(spec.Pos()).Line, Path: path, Name: name})
	}
	for _, decl := range file.Decls {
		where := declarationName(decl)
		ast.Inspect(decl, func(node ast.Node) bool {
			selector, ok := node.(*ast.SelectorExpr)
			if !ok {
				return true
			}
			if x, ok := selector.X.(*ast.Ident); ok {
				result.Selectors = append(result.Selectors, selectorFact{Line: fset.Position(selector.Pos()).Line, Where: where, X: x.Name, Name: selector.Sel.Name})
			}
			return true
		})
	}
	return result
}

func main() {
	input, err := io.ReadAll(os.Stdin)
	if err != nil {
		fmt.Fprintf(os.Stderr, "go-syntax: the standard input cannot be read: %v\n", err)
		os.Exit(1)
	}
	var sources []source
	if err := json.Unmarshal(input, &sources); err != nil {
		fmt.Fprintf(os.Stderr, "go-syntax: the standard input is no JSON array of sources: %v\n", err)
		os.Exit(1)
	}
	output := make([]facts, 0, len(sources))
	for _, src := range sources {
		output = append(output, read(src))
	}
	if err := json.NewEncoder(os.Stdout).Encode(output); err != nil {
		fmt.Fprintf(os.Stderr, "go-syntax: the facts cannot be written: %v\n", err)
		os.Exit(1)
	}
}
