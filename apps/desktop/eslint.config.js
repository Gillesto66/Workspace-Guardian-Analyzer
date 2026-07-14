import js from "@eslint/js";
import jsxA11y from "eslint-plugin-jsx-a11y";
import reactHooks from "eslint-plugin-react-hooks";
import reactRefresh from "eslint-plugin-react-refresh";
import tseslint from "typescript-eslint";

export default tseslint.config(
    { ignores: ["dist", "src-tauri", "node_modules"] },
    {
        // Phase 8 (docs/06-roadmap.md) : accessibilité clavier de base sur les écrans critiques —
        // fitness function mécanique, même esprit que `xtask check-fs-boundary`. `eslint-plugin-jsx-a11y`
        // ne déclare pas encore officiellement le support d'ESLint 10 (peer dep jusqu'à ^9 au moment de
        // l'ajout) ; ses règles n'utilisent que l'AST JSX, sans dépendre des internes d'ESLint changés en
        // v10 — vérifié en exécutant `eslint .` sans erreur avant de committer cette dépendance.
        // Installation : `npm install --force` (PAS `--legacy-peer-deps`, qui a laissé une dépendance
        // transitive de `@testing-library/react` non installée dans cet environnement).
        extends: [
            js.configs.recommended,
            ...tseslint.configs.recommended,
            jsxA11y.flatConfigs.recommended,
        ],
        files: ["**/*.{ts,tsx}"],
        languageOptions: {
            ecmaVersion: 2022,
        },
        plugins: {
            "react-hooks": reactHooks,
            "react-refresh": reactRefresh,
        },
        rules: {
            ...reactHooks.configs.recommended.rules,
            "react-refresh/only-export-components": ["warn", { allowConstantExport: true }],
            "@typescript-eslint/no-unused-vars": ["error", { argsIgnorePattern: "^_" }],
            "@typescript-eslint/no-explicit-any": "error",
        },
    },
);
