import {defineConfig} from "@rstest/core";

export default defineConfig({
    include: [
        "src/**/__tests__/**/*.test.ts",
        "packages/**/__tests__/**/*.test.ts",
    ],
    testEnvironment: "node",

    // Restore mocks between tests.
    resetMocks: true,
    restoreMocks: true,

    coverage: {
        include: ["src/**/*.ts", "packages/*/launcher/*.js"],
    },
});
