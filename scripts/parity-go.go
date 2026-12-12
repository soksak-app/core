// Prints the parity facts of Go sources as a JSON array, for the parity check (scripts/check-parity.mjs,
// docs/spec/host-parity.md#parity-facts). The standard input is a JSON array of objects {file, text, router, test}; the output holds
// one object for each of them, in their order: the file, and either the error of go/parser that refused the text or these facts, read
// from the syntax tree by the rules that scripts/parity/facts-js.mjs states for JavaScript and scripts/parity-rust for Rust:
//
//	routed, refused: in a router file, the string cases of each switch call.Command; a case whose body is one return of a call of
//	  fmt.Errorf or errors.New refuses its calls.
//	hostEvents: in a function of the parameters (name string, data []any), the string cases of a switch name and the strings that
//	  == or != compares with name.
//	sidecarEvents: the strings that == or != compares with the identifier event or a selector .Event, and the string cases of a
//	  switch of them.
//	requests: the first string argument of a call registry.Method, and the dotted strings that == or != compares with the
//	  identifier method or a selector .Method, or that a switch of them has as cases.
//	members: the json names of the fields of the first level of a struct type of a field Manifest or of a type whose name ends in
//	  Manifest, and exposes.<name> for the string index of a value named exposes or Exposes (an identifier or a selector).
//	drawing: each element-builder chain that sets a look, with the declaration that holds it and the line of its root. A chain is a
//	  call ui.<Name> whose result is an element of the UI tree (Hex, ParseSVG, ShapeText and ShapeRichTextWith only parse or compute
//	  values) with the methods chained on it, the methods chained on a variable of the function that it was assigned to, and the
//	  chains on the parameter of a func literal argument of one of them. It draws when one of those methods is a drawing setter of
//	  scripts/parity/drawing-setters.json or its root is ui.Icon or ui.Image, which draw a source; a chain of placement methods only
//	  draws nothing. A builder in an argument of a chain is a chain of its own.
//	strings: in a test file, every string literal.
//	contracts: in a test file, the ids of each comment // contract: <id>, ....
//
//	go run scripts/parity-go.go < sources.json
package main

import (
	_ "embed"
	"encoding/json"
	"fmt"
	"go/ast"
	"go/parser"
	"go/token"
	"io"
	"os"
	"reflect"
	"regexp"
	"strconv"
	"strings"
)

type source struct {
	File   string `json:"file"`
	Text   string `json:"text"`
	Router bool   `json:"router"`
	Test   bool   `json:"test"`
}

type site struct {
	Where string `json:"where"`
	Call  string `json:"call"`
	Line  int    `json:"line"`
}

type facts struct {
	File          string   `json:"file"`
	Error         string   `json:"error,omitempty"`
	Routed        []string `json:"routed"`
	Refused       []string `json:"refused"`
	HostEvents    []string `json:"hostEvents"`
	SidecarEvents []string `json:"sidecarEvents"`
	Requests      []string `json:"requests"`
	Members       []string `json:"members"`
	Listeners     []site   `json:"listeners"`
	Drawing       []site   `json:"drawing"`
	Strings       []string `json:"strings"`
	Contracts     []string `json:"contracts"`
}

//go:embed parity/drawing-setters.json
var drawingSettersJSON []byte

// drawingSetters are the methods of a chain that draw, and drawingRoots the builders that draw by themselves.
var drawingSetters, drawingRoots = func() (*regexp.Regexp, map[string]bool) {
	var file struct {
		Setters struct{ Go string } `json:"setters"`
		Parity  struct {
			Go struct {
				Methods []string `json:"methods"`
				Roots   []string `json:"roots"`
			} `json:"go"`
		} `json:"parity"`
	}
	if err := json.Unmarshal(drawingSettersJSON, &file); err != nil {
		panic(err)
	}
	roots := map[string]bool{}
	for _, root := range file.Parity.Go.Roots {
		roots[root] = true
	}
	names := append([]string{file.Setters.Go}, file.Parity.Go.Methods...)
	return regexp.MustCompile("^(?:" + strings.Join(names, "|") + ")$"), roots
}()

var dotted = regexp.MustCompile(`^[a-z]+(\.[a-z]+)+$`)
var contract = regexp.MustCompile(`^//\s*contract:\s*(.*)$`)

// isNonElementUIReader names mygo ui API calls that only parse or compute a value, not an element of the design.
func isNonElementUIReader(name string) bool {
	switch name {
	case "Hex", "ParseSVG", "ShapeText", "ShapeRichTextWith":
		return true
	default:
		return false
	}
}

// stringOf is the value of a string literal, or false.
func stringOf(expr ast.Expr) (string, bool) {
	literal, ok := expr.(*ast.BasicLit)
	if !ok || literal.Kind != token.STRING {
		return "", false
	}
	value, err := strconv.Unquote(literal.Value)
	return value, err == nil
}

// isIdent tells whether expr is the identifier name.
func isIdent(expr ast.Expr, name string) bool {
	ident, ok := expr.(*ast.Ident)
	return ok && ident.Name == name
}

// isSelector tells whether expr is a selector X.name of any X.
func isSelector(expr ast.Expr, name string) bool {
	selector, ok := expr.(*ast.SelectorExpr)
	return ok && selector.Sel.Name == name
}

// compared is each string that a == or != of binary compares with an operand for which side holds.
func compared(binary *ast.BinaryExpr, side func(ast.Expr) bool) []string {
	if binary.Op != token.EQL && binary.Op != token.NEQ {
		return nil
	}
	var found []string
	for _, pair := range [][2]ast.Expr{{binary.X, binary.Y}, {binary.Y, binary.X}} {
		if value, ok := stringOf(pair[1]); ok && side(pair[0]) {
			found = append(found, value)
		}
	}
	return found
}

// caseStrings is the string cases of each case clause of a switch.
func caseStrings(body *ast.BlockStmt) []string {
	var found []string
	for _, statement := range body.List {
		if clause, ok := statement.(*ast.CaseClause); ok {
			for _, expr := range clause.List {
				if value, ok := stringOf(expr); ok {
					found = append(found, value)
				}
			}
		}
	}
	return found
}

// refuses tells whether the body of a case is one return of a call of fmt.Errorf or errors.New.
func refuses(body []ast.Stmt) bool {
	if len(body) != 1 {
		return false
	}
	ret, ok := body[0].(*ast.ReturnStmt)
	if !ok || len(ret.Results) != 1 {
		return false
	}
	call, ok := ret.Results[0].(*ast.CallExpr)
	if !ok {
		return false
	}
	selector, ok := call.Fun.(*ast.SelectorExpr)
	if !ok {
		return false
	}
	return (isIdent(selector.X, "fmt") && selector.Sel.Name == "Errorf") || (isIdent(selector.X, "errors") && selector.Sel.Name == "New")
}

// declarationName is the name of a top-level declaration, a method as <Receiver>.<name>.
func declarationName(decl ast.Decl) string {
	switch decl := decl.(type) {
	case *ast.FuncDecl:
		if decl.Recv != nil && len(decl.Recv.List) == 1 {
			receiver := decl.Recv.List[0].Type
			if star, ok := receiver.(*ast.StarExpr); ok {
				receiver = star.X
			}
			if index, ok := receiver.(*ast.IndexExpr); ok {
				receiver = index.X
			}
			if ident, ok := receiver.(*ast.Ident); ok {
				return ident.Name + "." + decl.Name.Name
			}
		}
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

// eventHandler tells whether a function has the parameters (name string, data []any).
func eventHandler(function *ast.FuncDecl) bool {
	params := function.Type.Params.List
	if len(params) != 2 || len(params[0].Names) != 1 || len(params[1].Names) != 1 {
		return false
	}
	if params[0].Names[0].Name != "name" || !isIdent(params[0].Type, "string") || params[1].Names[0].Name != "data" {
		return false
	}
	array, ok := params[1].Type.(*ast.ArrayType)
	return ok && array.Len == nil && isIdent(array.Elt, "any")
}

// jsonNames is the json names of the fields of the first level of a struct type.
func jsonNames(structure *ast.StructType) []string {
	var names []string
	for _, field := range structure.Fields.List {
		if field.Tag == nil || len(field.Names) == 0 {
			continue
		}
		tag, err := strconv.Unquote(field.Tag.Value)
		if err != nil {
			continue
		}
		name := strings.Split(reflect.StructTag(tag).Get("json"), ",")[0]
		if name != "" && name != "-" {
			names = append(names, name)
		}
	}
	return names
}

// uiRoot is the name of a call ui.<Name> that builds an element, or "".
func uiRoot(call *ast.CallExpr) string {
	selector, ok := call.Fun.(*ast.SelectorExpr)
	if !ok || !isIdent(selector.X, "ui") || isNonElementUIReader(selector.Sel.Name) {
		return ""
	}
	return selector.Sel.Name
}

// chainOf walks a method chain down its receivers: the root call ui.<Name> (nil when the chain has none), the identifier that
// the chain starts from instead (nil otherwise), each method call of the chain from the outermost in, and the expression where
// the walk stopped when it found neither (nil otherwise), whose calls are chains of their own.
func chainOf(call *ast.CallExpr) (root *ast.CallExpr, start *ast.Ident, links []*ast.CallExpr, base ast.Expr) {
	var expr ast.Expr = call
	for {
		expr = ast.Unparen(expr)
		switch node := expr.(type) {
		case *ast.Ident:
			return nil, node, links, nil
		case *ast.CallExpr:
			if uiRoot(node) != "" {
				return node, nil, links, nil
			}
			if selector, ok := node.Fun.(*ast.SelectorExpr); ok {
				links = append(links, node)
				expr = selector.X
				continue
			}
		}
		return nil, nil, links, expr
	}
}

// drawingSites are the chains of a declaration that set a look, as described for drawing above.
func drawingSites(decl ast.Decl, where string, fset *token.FileSet) []site {
	type chain struct {
		root  *ast.CallExpr
		draws bool
	}
	var chains []*chain
	// The chain that a variable holds, by its object: the identifier of its declaration.
	held := map[string]*chain{}
	inChain := map[*ast.CallExpr]bool{}
	draws := func(links []*ast.CallExpr) bool {
		for _, link := range links {
			if drawingSetters.MatchString(link.Fun.(*ast.SelectorExpr).Sel.Name) {
				return true
			}
		}
		return false
	}
	// visit reads one chain of a call that no outer chain holds, and the chains of its arguments.
	var visit func(node ast.Node, scope string) bool
	read := func(call *ast.CallExpr, scope string) *chain {
		root, start, links, base := chainOf(call)
		var found *chain
		switch {
		case root != nil:
			found = &chain{root: root, draws: drawingRoots[uiRoot(root)]}
			chains = append(chains, found)
		case start != nil && len(links) > 0:
			found = held[scope+" "+start.Name]
		}
		if found != nil {
			inChain[call] = true
			for _, link := range links {
				inChain[link] = true
			}
			found.draws = found.draws || draws(links)
		}
		args := [][]ast.Expr{}
		for _, link := range links {
			args = append(args, link.Args)
		}
		if root != nil {
			args = append(args, root.Args)
		}
		if base != nil {
			// A call of a function value, or a receiver that is no chain, holds chains of its own.
			if inner, ok := base.(*ast.CallExpr); ok {
				ast.Inspect(inner.Fun, func(node ast.Node) bool { return visit(node, scope) })
				args = append(args, inner.Args)
			} else {
				ast.Inspect(base, func(node ast.Node) bool { return visit(node, scope) })
			}
		}
		for _, list := range args {
			for _, arg := range list {
				// A func literal of a chain that takes its element styles that element: the chains on its parameter join it.
				if literal, ok := arg.(*ast.FuncLit); ok && found != nil {
					for _, field := range literal.Type.Params.List {
						for _, name := range field.Names {
							held[scope+" "+name.Name] = found
						}
					}
				}
				ast.Inspect(arg, func(inner ast.Node) bool { return visit(inner, scope) })
			}
		}
		return found
	}
	visit = func(node ast.Node, scope string) bool {
		switch node := node.(type) {
		case *ast.AssignStmt:
			if len(node.Lhs) == len(node.Rhs) {
				for index, rhs := range node.Rhs {
					call, ok := ast.Unparen(rhs).(*ast.CallExpr)
					ident, named := node.Lhs[index].(*ast.Ident)
					if !ok || inChain[call] {
						continue
					}
					found := read(call, scope)
					if named && ident.Name != "_" {
						if found != nil {
							held[scope+" "+ident.Name] = found
						} else if node.Tok == token.DEFINE {
							delete(held, scope+" "+ident.Name)
						}
					}
				}
				for _, lhs := range node.Lhs {
					ast.Inspect(lhs, func(inner ast.Node) bool { return visit(inner, scope) })
				}
				return false
			}
		case *ast.ValueSpec:
			if len(node.Names) == len(node.Values) {
				for index, value := range node.Values {
					if call, ok := ast.Unparen(value).(*ast.CallExpr); ok && !inChain[call] {
						if found := read(call, scope); found != nil && node.Names[index].Name != "_" {
							held[scope+" "+node.Names[index].Name] = found
						}
					}
				}
				return false
			}
		case *ast.CallExpr:
			if !inChain[node] {
				read(node, scope)
			}
			return false
		}
		return true
	}
	ast.Inspect(decl, func(node ast.Node) bool { return visit(node, "") })
	var sites []site
	for _, found := range chains {
		if found.draws {
			sites = append(sites, site{Where: where, Call: "ui." + uiRoot(found.root), Line: fset.Position(found.root.Pos()).Line})
		}
	}
	return sites
}

func read(src source) facts {
	result := facts{File: src.File, Routed: []string{}, Refused: []string{}, HostEvents: []string{}, SidecarEvents: []string{},
		Requests: []string{}, Members: []string{}, Listeners: []site{}, Drawing: []site{}, Strings: []string{}, Contracts: []string{}}
	fset := token.NewFileSet()
	file, err := parser.ParseFile(fset, src.File, src.Text, parser.ParseComments|parser.SkipObjectResolution)
	if err != nil {
		result.Error = err.Error()
		return result
	}
	sidecar := func(expr ast.Expr) bool { return isIdent(expr, "event") || isSelector(expr, "Event") }
	method := func(expr ast.Expr) bool { return isIdent(expr, "method") || isSelector(expr, "Method") }
	for _, decl := range file.Decls {
		where := declarationName(decl)
		if function, ok := decl.(*ast.FuncDecl); ok && function.Body != nil && eventHandler(function) {
			ast.Inspect(function.Body, func(node ast.Node) bool {
				switch node := node.(type) {
				case *ast.SwitchStmt:
					if node.Tag != nil && isIdent(node.Tag, "name") {
						result.HostEvents = append(result.HostEvents, caseStrings(node.Body)...)
					}
				case *ast.BinaryExpr:
					result.HostEvents = append(result.HostEvents, compared(node, func(expr ast.Expr) bool { return isIdent(expr, "name") })...)
				}
				return true
			})
		}
		result.Drawing = append(result.Drawing, drawingSites(decl, where, fset)...)
		ast.Inspect(decl, func(node ast.Node) bool {
			switch node := node.(type) {
			case *ast.SwitchStmt:
				if node.Tag == nil {
					return true
				}
				if src.Router && isSelector(node.Tag, "Command") && isIdent(node.Tag.(*ast.SelectorExpr).X, "call") {
					for _, statement := range node.Body.List {
						clause, ok := statement.(*ast.CaseClause)
						if !ok {
							continue
						}
						for _, expr := range clause.List {
							if value, ok := stringOf(expr); ok {
								if refuses(clause.Body) {
									result.Refused = append(result.Refused, value)
								} else {
									result.Routed = append(result.Routed, value)
								}
							}
						}
					}
				}
				if sidecar(node.Tag) {
					result.SidecarEvents = append(result.SidecarEvents, caseStrings(node.Body)...)
				}
				if method(node.Tag) {
					for _, value := range caseStrings(node.Body) {
						if dotted.MatchString(value) {
							result.Requests = append(result.Requests, value)
						}
					}
				}
			case *ast.BinaryExpr:
				result.SidecarEvents = append(result.SidecarEvents, compared(node, sidecar)...)
				for _, value := range compared(node, method) {
					if dotted.MatchString(value) {
						result.Requests = append(result.Requests, value)
					}
				}
			case *ast.CallExpr:
				selector, ok := node.Fun.(*ast.SelectorExpr)
				if !ok {
					return true
				}
				if selector.Sel.Name == "Method" && (isIdent(selector.X, "registry") || isSelector(selector.X, "registry")) && len(node.Args) > 0 {
					if value, ok := stringOf(node.Args[0]); ok {
						result.Requests = append(result.Requests, value)
					}
				}
			case *ast.Field:
				if structure, ok := node.Type.(*ast.StructType); ok && len(node.Names) == 1 && node.Names[0].Name == "Manifest" {
					result.Members = append(result.Members, jsonNames(structure)...)
				}
			case *ast.TypeSpec:
				if structure, ok := node.Type.(*ast.StructType); ok && strings.HasSuffix(node.Name.Name, "Manifest") {
					result.Members = append(result.Members, jsonNames(structure)...)
				}
			case *ast.IndexExpr:
				if isIdent(node.X, "exposes") || isIdent(node.X, "Exposes") || isSelector(node.X, "exposes") || isSelector(node.X, "Exposes") {
					if value, ok := stringOf(node.Index); ok {
						result.Members = append(result.Members, "exposes."+value)
					}
				}
			case *ast.BasicLit:
				if value, ok := stringOf(node); ok && src.Test {
					result.Strings = append(result.Strings, value)
				}
			}
			return true
		})
	}
	if src.Test {
		for _, group := range file.Comments {
			for _, comment := range group.List {
				if match := contract.FindStringSubmatch(comment.Text); match != nil {
					for _, id := range strings.Split(match[1], ",") {
						if id = strings.TrimSpace(id); id != "" {
							result.Contracts = append(result.Contracts, id)
						}
					}
				}
			}
		}
	}
	return result
}

func main() {
	input, err := io.ReadAll(os.Stdin)
	if err != nil {
		fmt.Fprintf(os.Stderr, "parity-go: the standard input cannot be read: %v\n", err)
		os.Exit(1)
	}
	var sources []source
	if err := json.Unmarshal(input, &sources); err != nil {
		fmt.Fprintf(os.Stderr, "parity-go: the standard input is no JSON array of sources: %v\n", err)
		os.Exit(1)
	}
	output := make([]facts, 0, len(sources))
	for _, src := range sources {
		output = append(output, read(src))
	}
	if err := json.NewEncoder(os.Stdout).Encode(output); err != nil {
		fmt.Fprintf(os.Stderr, "parity-go: the facts cannot be written: %v\n", err)
		os.Exit(1)
	}
}
