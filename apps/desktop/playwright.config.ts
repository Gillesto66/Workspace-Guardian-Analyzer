import { defineConfig, devices } from "@playwright/test";

/**
 * E2E contre le frontend seul, backend Tauri mocké (docs/adr/0007) — pas de pilotage WebDriver natif.
 */
export default defineConfig({
    testDir: "./tests/e2e",
    fullyParallel: true,
    forbidOnly: !!process.env.CI,
    retries: process.env.CI ? 1 : 0,
    reporter: "html",
    use: {
        baseURL: "http://localhost:4173",
        trace: "on-first-retry",
    },
    webServer: {
        command: "npm run preview -- --port 4173",
        url: "http://localhost:4173",
        reuseExistingServer: !process.env.CI,
    },
    projects: [{ name: "chromium", use: { ...devices["Desktop Chrome"] } }],
});
