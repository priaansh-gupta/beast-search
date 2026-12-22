import type { BeastHook, HookEvent } from "./types.ts";

export async function runBeforeHooks(
  hooks: readonly BeastHook[],
  event: HookEvent,
): Promise<void> {
  for (const hook of hooks) {
    if (typeof hook.beforeCall === "function") {
      await hook.beforeCall(event);
    }
  }
}

export async function runAfterHooks(
  hooks: readonly BeastHook[],
  event: HookEvent,
): Promise<void> {
  for (const hook of hooks) {
    if (typeof hook.afterCall === "function") {
      await hook.afterCall(event);
    }
  }
}

export async function runErrorHooks(
  hooks: readonly BeastHook[],
  event: HookEvent,
): Promise<void> {
  for (const hook of hooks) {
    if (typeof hook.onError === "function") {
      await hook.onError(event);
    }
  }
}
