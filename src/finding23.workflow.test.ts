import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { describe, expect, it } from "vitest";
import { parse } from "yaml";

type Workflow = {
  on?: {
    push?: unknown;
    pull_request?: unknown;
    workflow_dispatch?: unknown;
  };
  jobs?: Record<string, { steps?: Array<{ uses?: string }> }>;
};

function collectUses(node: unknown, found: string[] = []): string[] {
  if (Array.isArray(node)) {
    for (const value of node) collectUses(value, found);
    return found;
  }
  if (node && typeof node === "object") {
    for (const [key, value] of Object.entries(node as Record<string, unknown>)) {
      if (key === "uses" && typeof value === "string") found.push(value);
      else collectUses(value, found);
    }
  }
  return found;
}

describe("Finding 23 Windows workflow", () => {
  it("parses cleanly, runs on every push, and pins every action to a 40-character commit SHA", () => {
    const path = resolve(__dirname, "../.github/workflows/build-windows.yml");
    const text = readFileSync(path, "utf8");
    const workflow = parse(text) as Workflow;
    expect(workflow).toBeTruthy();
    expect(workflow.on?.push).toBeDefined();
    expect(workflow.on?.push).not.toEqual({ branches: ["main", "master"] });
    expect(workflow.on?.pull_request).toBeDefined();
    expect(workflow.on?.workflow_dispatch).toBeDefined();

    const uses = collectUses(workflow);
    expect(uses.length).toBeGreaterThan(0);
    for (const value of uses) {
      const sha = value.split("@")[1] ?? "";
      expect(sha).toMatch(/^[0-9a-f]{40}$/);
    }
  });
});
