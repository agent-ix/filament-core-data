import { configDefaults, defineConfig } from "vitest/config";

export default defineConfig({
	test: {
		// A linked worktree checked out under `.worktrees/` holds a full copy of the
		// test tree; discovery must not collect it.
		exclude: [...configDefaults.exclude, "**/.worktrees/**"],
	},
});
