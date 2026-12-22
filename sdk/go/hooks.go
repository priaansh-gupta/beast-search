package beastsearch

import (
	"context"
	"time"
)

// HookEvent carries metadata for BeforeCall, AfterCall, and OnError hooks.
type HookEvent struct {
	Phase    string
	Command  string
	Args     []string
	Binary   string
	Time     time.Time
	Duration time.Duration
	ExitCode int
	Stdout   string
	Stderr   string
	Err      error
}

// Hook observes CLI invocations executed by Client.
type Hook interface {
	BeforeCall(ctx context.Context, event HookEvent)
	AfterCall(ctx context.Context, event HookEvent)
	OnError(ctx context.Context, event HookEvent)
}

// FuncHook adapts callback functions into a Hook.
type FuncHook struct {
	Before func(ctx context.Context, event HookEvent)
	After  func(ctx context.Context, event HookEvent)
	Error  func(ctx context.Context, event HookEvent)
}

func (h FuncHook) BeforeCall(ctx context.Context, event HookEvent) {
	if h.Before != nil {
		h.Before(ctx, event)
	}
}

func (h FuncHook) AfterCall(ctx context.Context, event HookEvent) {
	if h.After != nil {
		h.After(ctx, event)
	}
}

func (h FuncHook) OnError(ctx context.Context, event HookEvent) {
	if h.Error != nil {
		h.Error(ctx, event)
	}
}

func runBeforeHooks(ctx context.Context, hooks []Hook, event HookEvent) {
	for _, h := range hooks {
		if h != nil {
			h.BeforeCall(ctx, event)
		}
	}
}

func runAfterHooks(ctx context.Context, hooks []Hook, event HookEvent) {
	for _, h := range hooks {
		if h != nil {
			h.AfterCall(ctx, event)
		}
	}
}

func runErrorHooks(ctx context.Context, hooks []Hook, event HookEvent) {
	for _, h := range hooks {
		if h != nil {
			h.OnError(ctx, event)
		}
	}
}
