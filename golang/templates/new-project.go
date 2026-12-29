//go:build ignore

// Command new-project creates a project from a reference and the templates.
// Run it from any directory:
//
//	go run <handbook>/golang/templates/new-project.go \
//	    -shape http -module github.com/acme/orders -dest ~/git/orders
//
// For a service of a suite, name its directory in the module path. The command then
// puts the workflows into the root of the repository:
//
//	-module github.com/acme/shop/services/orders -dest ~/git/shop/services/orders
//
// The shapes are http, grpc, worker, cli and library. The destination must be
// absent or empty. The next steps are in golang/checklists/new-project.md.
package main

import (
	"errors"
	"flag"
	"fmt"
	"io/fs"
	"os"
	"os/exec"
	"path"
	"path/filepath"
	"regexp"
	"runtime"
	"slices"
	"strings"
)

// shape says what a project needs.
type shape struct {
	// reference is the module that supplies the code. Without code, the project
	// starts from its tool files.
	reference string
	code      bool
	// features are the regions of the templates that stay.
	features []string
	// skip lists the templates that the shape does not use.
	skip []string
}

var (
	deployable = []string{"cmd-cli-main.go.txt", "adr-template.md"}
	noImage    = []string{
		"adr-template.md", "Dockerfile", ".dockerignore", "docker-compose.yml", "k8s-deployment.yaml",
		"k8s-migrate-job.yaml", "github-workflows-release.yml", "runbook.md",
	}
	shapes = map[string]shape{
		"http":    {"exampleservice", true, []string{"image", "database", "contract", "service", "auth"}, deployable},
		"grpc":    {"examplegrpc", true, []string{"image", "contract", "service", "auth", "grpc"}, append(slices.Clone(deployable), "k8s-migrate-job.yaml")},
		"worker":  {"exampleworker", true, []string{"image", "database", "broker", "worker"}, deployable},
		"cli":     {"exampleservice", false, nil, noImage},
		"library": {"exampleservice", false, nil, append(slices.Clone(noImage), "cmd-cli-main.go.txt")},
	}
)

var indexRow = regexp.MustCompile("(?m)^\\| \\[[^\\]]+\\]\\(([^)]+)\\) \\| `([^`]+)`")

// project is one run of the command.
type project struct {
	shape   shape
	golang  string // the golang/ directory of the handbook
	dest    string
	app     string
	subdir  string // services/orders in a suite, and empty in a repository of its own
	replace *strings.Replacer
}

func main() {
	if err := run(); err != nil {
		fmt.Fprintln(os.Stderr, "new-project:", err)
		os.Exit(1)
	}
}

func run() error {
	name := flag.String("shape", "", "http, grpc, worker, cli or library")
	module := flag.String("module", "", "module path, for example github.com/acme/orders")
	dest := flag.String("dest", "", "directory of the new project")
	ref := flag.String("ref", "main", "handbook revision that the project links to")
	flag.Parse()
	p, err := newProject(*name, *module, *dest, *ref)
	if err != nil {
		return err
	}
	if err := p.copyReference(); err != nil {
		return err
	}
	if err := p.install(); err != nil {
		return err
	}
	if !p.shape.code {
		if err := p.writeStarter(path.Base(*module), *name == "library"); err != nil {
			return err
		}
	}
	return p.finish()
}

// finish makes the project consistent after the replacements. Generated code
// can hold the old module path in a form that text replacement breaks.
func (p *project) finish() error {
	var commands [][]string
	if p.subdir == "" {
		commands = append(commands, []string{"git", "init", "--quiet"})
	}
	if p.shape.code {
		commands = append(commands, []string{"make", "gen"})
	}
	commands = append(commands, []string{"go", "mod", "tidy"}, []string{"make", "fmt"})
	for _, command := range commands {
		if err := p.run(command); err != nil {
			return err
		}
	}
	fmt.Printf("created %s\nnext: cd %s && make verify\nthen follow golang/checklists/new-project.md\n", p.dest, p.dest)
	return nil
}

func newProject(name, module, dest, ref string) (*project, error) {
	s, ok := shapes[name]
	parts := strings.Split(module, "/")
	if !ok || len(parts) < 3 || dest == "" {
		return nil, errors.New("set -shape, a -module of the form host/organization/repository, and -dest; see -help")
	}
	subdir := strings.Join(parts[3:], "/")
	if subdir != "" && !strings.HasSuffix(filepath.ToSlash(filepath.Clean(dest)), "/"+subdir) {
		return nil, fmt.Errorf("the module is in %s of its repository, so -dest must end in it", subdir)
	}
	if entries, err := os.ReadDir(dest); err == nil && len(entries) > 0 {
		return nil, fmt.Errorf("%s is not empty", dest)
	}
	_, self, _, ok := runtime.Caller(0)
	if !ok {
		return nil, errors.New("cannot find the handbook")
	}
	app := parts[len(parts)-1]
	return &project{
		shape: s, golang: filepath.Dir(filepath.Dir(self)), dest: dest, app: app, subdir: subdir,
		replace: strings.NewReplacer(
			"github.com/org/repo", module, "github.com/example/"+s.reference, module, s.reference, app,
			"<app>", app, "<org>", strings.ToLower(parts[1]), "<repo>", strings.ToLower(parts[2]),
			"<HANDBOOK_URL>", "https://github.com/BonzTM/coding-handbook/blob/"+ref+"/golang",
		),
	}, nil
}

// copyReference copies the files that Git tracks. Without code, it copies only
// the tool files.
func (p *project) copyReference() error {
	source := filepath.Join(p.golang, "reference", p.shape.reference)
	list := exec.Command("git", "ls-files", "-z")
	list.Dir = source
	out, err := list.Output()
	if err != nil {
		return fmt.Errorf("list the reference files: %w", err)
	}
	for file := range strings.SplitSeq(strings.TrimRight(string(out), "\x00"), "\x00") {
		tool := strings.HasPrefix(file, "tools/") || file == ".gitignore" || file == ".editorconfig"
		if !p.shape.code && !tool {
			continue
		}
		text, err := os.ReadFile(filepath.Join(source, file))
		if err != nil {
			return err
		}
		if err := p.write(p.replace.Replace(file), string(text)); err != nil {
			return err
		}
	}
	return nil
}

// install copies the templates to the places that the Template Index names.
func (p *project) install() error {
	templates := filepath.Join(p.golang, "templates")
	index, err := os.ReadFile(filepath.Join(templates, "README.md"))
	if err != nil {
		return err
	}
	for _, row := range indexRow.FindAllStringSubmatch(string(index), -1) {
		if slices.Contains(p.shape.skip, row[1]) {
			continue
		}
		text, err := os.ReadFile(filepath.Join(templates, row[1]))
		if err != nil {
			return err
		}
		target, content := p.place(p.replace.Replace(row[2]), p.selectRegions(string(text)))
		if target == "" {
			continue
		}
		if err := p.write(target, content); err != nil {
			return err
		}
	}
	return nil
}

// place returns where a file goes. GitHub reads .github only in the root of a
// repository, so a service of a suite puts its workflows there and has no other
// file of that directory.
func (p *project) place(target, content string) (string, string) {
	if p.subdir == "" {
		return target, content
	}
	// The release workflow of a suite publishes one image for each service.
	content = strings.ReplaceAll(content, "ghcr.io/<org>/<repo>@", "ghcr.io/<org>/<repo>/<app>@")
	if !strings.HasPrefix(target, ".github/") {
		return target, content
	}
	name, isWorkflow := strings.CutPrefix(target, ".github/workflows/")
	if !isWorkflow {
		return "", ""
	}
	root := strings.Repeat("../", strings.Count(p.subdir, "/")+1)
	content = strings.ReplaceAll(content, "SERVICE_DIR: .\n", "SERVICE_DIR: "+p.subdir+"\n")
	content = strings.ReplaceAll(content, `tags: ["v*"]`, fmt.Sprintf("tags: [%q]", p.app+"/v*"))
	content = strings.Replace(content, "\nname: ", "\nname: "+p.app+"-", 1)
	return root + ".github/workflows/" + p.app + "-" + name, content
}

// selectRegions keeps the lines of the wanted regions and drops the others. A
// region can hold another one.
func (p *project) selectRegions(text string) string {
	var out strings.Builder
	keep := []bool{true}
	for line := range strings.Lines(text) {
		name, starts := strings.CutPrefix(strings.TrimSpace(line), "# region ")
		switch {
		case starts:
			keep = append(keep, keep[len(keep)-1] && slices.Contains(p.shape.features, name))
		case strings.TrimSpace(line) == "# endregion" && len(keep) > 1:
			keep = keep[:len(keep)-1]
		case keep[len(keep)-1]:
			out.WriteString(line)
		}
	}
	return out.String()
}

func (p *project) write(name, text string) error {
	file := filepath.Join(p.dest, name)
	if err := os.MkdirAll(filepath.Dir(file), 0o755); err != nil {
		return err
	}
	return os.WriteFile(file, []byte(p.replace.Replace(text)), fs.FileMode(0o644))
}

// writeStarter creates the module of a shape that has no reference.
func (p *project) writeStarter(name string, library bool) error {
	goMod, err := os.ReadFile(filepath.Join(p.golang, "reference", p.shape.reference, "go.mod"))
	if err != nil {
		return err
	}
	version := regexp.MustCompile(`(?m)^go .+$`).Find(goMod)
	files := map[string]string{
		"go.mod":     fmt.Sprintf("module github.com/org/repo\n\n%s\n", version),
		"project.mk": "# Project-specific values and targets for the shared Makefile.\n",
	}
	if library {
		pkg := regexp.MustCompile(`[^a-z0-9]`).ReplaceAllString(strings.ToLower(name), "")
		files[pkg+".go"] = "// Package " + pkg + " is the public surface. Replace this file.\npackage " + pkg + "\n"
	}
	for file, text := range files {
		if err := p.write(file, text); err != nil {
			return err
		}
	}
	return nil
}

func (p *project) run(command []string) error {
	cmd := exec.Command(command[0], command[1:]...)
	cmd.Dir, cmd.Stdout, cmd.Stderr = p.dest, os.Stderr, os.Stderr
	cmd.Env = append(os.Environ(), "GOWORK=off")
	if err := cmd.Run(); err != nil {
		return fmt.Errorf("%s: %w", strings.Join(command, " "), err)
	}
	return nil
}
