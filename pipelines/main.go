package main

import (
	"context"

	"dagger/sunangel/internal/dagger"
)

const (
	RustVersion     = "1.100"
	GoVersion       = "1.27"
	GolangCiVersion = "2.16"
	BunVersion      = "1.5"
	GitPagesVersion = "1.13.2"

	AlpineVersion = "3.25"

	RustBinaryTargetx86_64Alpine = "x86_64-unknown-linux-musl"
	GoBinaryTargetOS             = "linux"
	GoBinaryTargetArch           = "amd64"
	TargetContainerPlatform      = "linux/amd64"
)

type Sunangel struct{}

// Build backend and run extensive testing
func (m *Sunangel) BuildAndTestBackend(
	ctx context.Context,
	// +defaultPath="/"
	source *dagger.Directory,
) error {
	g := goBuilder()

	err := g.Vet(ctx, source)
	if err != nil {
		return err
	}

	err = g.Test(ctx, source)
	if err != nil {
		return err
	}

	err = g.Lint(ctx, source)
	if err != nil {
		return err
	}

	r := rustBuilder()

	err = r.Check(ctx, source)
	if err != nil {
		return err
	}

	err = r.Test(ctx, source)
	if err != nil {
		return err
	}

	err = r.Lint(ctx, source)
	if err != nil {
		return err
	}

	return nil
}

// Checks that all code compiles
func (m *Sunangel) Check(
	ctx context.Context,
	// +defaultPath="/"
	source *dagger.Directory,
) error {
	err := m.CheckGo(ctx, source)
	if err != nil {
		return err
	}

	err = m.CheckRust(ctx, source)
	return err
}

// Checks that the go code compiles
func (m *Sunangel) CheckGo(
	ctx context.Context,
	// +defaultPath="/"
	source *dagger.Directory,
) error {
	return goBuilder().Vet(ctx, source)
}

// Checks that the rust code compiles
func (m *Sunangel) CheckRust(
	ctx context.Context,
	// +defaultPath="/"
	source *dagger.Directory,
) error {
	return rustBuilder().Check(ctx, source)
}

// Run linters
func (m *Sunangel) Lint(
	ctx context.Context,
	// +defaultPath="/"
	source *dagger.Directory,
) error {
	if err := goBuilder().Lint(ctx, source); err != nil {
		return err
	}

	if err := rustBuilder().Lint(ctx, source); err != nil {
		return err
	}

	return nil
}

// Run unit tests
func (m *Sunangel) Test(
	ctx context.Context,
	// +defaultPath="/"
	source *dagger.Directory,
) error {
	if err := goBuilder().Test(ctx, source); err != nil {
		return err
	}

	if err := rustBuilder().Test(ctx, source); err != nil {
		return err
	}

	return nil
}

// Build frontend
func (m *Sunangel) BuildFrontend(
	ctx context.Context,
	// +defaultPath="/front"
	source *dagger.Directory,
) *dagger.Directory {
	return bunBuilder(source).
		WithExec([]string{"bun", "install"}).
		WithExec([]string{"bun", "run", "build"}).
		Directory("dist")
}
