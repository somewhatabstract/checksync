import js from "@eslint/js";
import prettierConfig from "eslint-config-prettier";
import eslintComments from "eslint-plugin-eslint-comments";
import _import from "eslint-plugin-import";
import jest from "eslint-plugin-jest";
import prettier from "eslint-plugin-prettier";
import globals from "globals";
import tseslint from "typescript-eslint";

export default [
    {
        ignores: [
            "**/node_modules",
            "**/coverage",
            "**/dist",
            "**/__examples__/**",
        ],
    },
    js.configs.recommended,
    ...tseslint.configs.recommended,
    prettierConfig,
    {
        plugins: {
            "eslint-comments": eslintComments,
            import: _import,
            jest,
            prettier,
        },

        // The Jest rules work for Rstest too, once they know what it's called.
        settings: {
            jest: {globalPackage: "@rstest/core", version: 30},
            "import/parsers": {"@typescript-eslint/parser": [".ts"]},
            "import/resolver": {typescript: true},
        },

        languageOptions: {
            globals: {
                ...globals.node,
            },
        },
    },
    {
        files: [
            "**/src/**",
            "**/bin/**",
            "**/launcher/**",
            "**/__tests__/**/*.ts",
            "**/__mocks__/**/*.ts",
        ],

        rules: {
            "constructor-super": "error",
            curly: "error",
            eqeqeq: ["error", "allow-null"],
            "guard-for-in": "error",
            "linebreak-style": ["error", "unix"],
            "no-alert": "error",
            "no-array-constructor": "error",
            "no-console": "error",
            "no-debugger": "error",
            "no-dupe-class-members": "error",
            "no-dupe-keys": "error",
            "no-extra-bind": "error",
            "no-new": "error",
            "no-new-func": "error",
            "no-new-object": "error",
            "no-throw-literal": "error",
            "@typescript-eslint/no-invalid-this": "error",
            "no-with": "error",
            "no-async-promise-executor": "error",
            "no-const-assign": "error",

            "no-else-return": [
                "error",
                {
                    allowElseIf: false,
                },
            ],

            "no-irregular-whitespace": "off",
            "no-multi-str": "error",
            "no-prototype-builtins": "off",
            "no-return-await": "error",
            "no-this-before-super": "error",
            "no-useless-catch": "off",
            "no-useless-call": "error",
            "no-undef": "error",
            "no-unexpected-multiline": "error",
            "no-unreachable": "error",
            "no-unused-expressions": "error",
            "no-var": "error",
            "one-var": ["error", "never"],
            "prefer-const": "error",
            "prefer-spread": "error",
            "require-await": "error",
            "require-yield": "error",
            "prefer-template": "off",
            "arrow-parens": "off",
            "prefer-arrow-callback": "off",
            "no-case-declarations": "off",
            "valid-jsdoc": "off",
            "require-jsdoc": "off",
            "eslint-comments/no-unlimited-disable": "error",
            "eslint-comments/no-unused-disable": "error",

            "import/extensions": [
                "error",
                "never",
                {
                    ignorePackages: true,

                    pattern: {
                        json: "always",
                    },
                },
            ],

            "import/no-cycle": [
                "error",
                {
                    ignoreExternal: true,
                    commonjs: true,
                    maxDepth: 6,
                },
            ],

            "import/named": "error",

            // NOTE(2024-06-14): These two rules have to be turned off for now
            // as they don't work with the new flat config file that ESLint 9
            // requires.
            // https://github.com/import-js/eslint-plugin-import/issues/2556
            "import/default": "off",
            "import/namespace": "off",

            "import/no-unassigned-import": [
                "error",
                {
                    allow: ["@rstest/core"],
                },
            ],

            "jest/no-focused-tests": "error",
            "jest/no-identical-title": "error",
            "jest/prefer-to-contain": "error",
            "jest/prefer-to-have-length": "error",
            "jest/valid-title": "error",

            // The settings are in .prettierrc.js.
            "prettier/prettier": "error",

            camelcase: ["error", {properties: "never"}],
            "max-lines": ["error", 1000],

            // We only use `any` where it's worth it, such as in tests' fakes.
            "@typescript-eslint/no-explicit-any": "off",
            "@typescript-eslint/no-unused-vars": [
                "error",
                {
                    args: "none",
                    caughtErrors: "none",
                    varsIgnorePattern: "^_*$",
                },
            ],
            // Without these, adding an enum member can change the others.
            "@typescript-eslint/prefer-enum-initializers": "error",
            "@typescript-eslint/prefer-literal-enum-member": "error",
        },
    },
    {
        files: ["**/*.test.ts"],

        rules: {
            "@typescript-eslint/no-empty-function": "off",
            "max-lines": "off",
        },
    },

    {
        files: ["**/bin/**", "**/launcher/**", "packages/*/scripts/**"],

        rules: {
            "import/extensions": "off",
            "@typescript-eslint/no-require-imports": "off",
        },
    },
];
