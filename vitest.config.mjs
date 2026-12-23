import { configDefaults, defineConfig } from "vitest/config";

export default defineConfig({
	test: {
		include: ["test/**/*.test.ts"],
		// A linked worktree checked out under `.worktrees/` holds a full copy of the
		// test tree; discovery must not collect it.
		exclude: [...configDefaults.exclude, "**/.worktrees/**"],
		// The tests start compilers and interpreters of their own.
		maxWorkers: 2,
	},
});
