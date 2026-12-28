// Single source of truth for the product identity (P1-10).
//
// The app called itself three different things ("Vanta Studio" in the README,
// "VantaDB Studio" in the window title, "vantadb-desktop" as productName) and
// hardcoded its version in the shell footer. UI surfaces must import from here;
// `productName`/`identifier` in tauri.conf.json stay as-is (bundle identity,
// changing them orphans installed profiles).
import pkg from "../../package.json";

/** Human product name — window title, titlebar, about, docs. */
export const APP_NAME = "VantaDB Studio";

/** One-line descriptor — installer metadata, about dialog. */
export const APP_TAGLINE = "local-first vector memory workbench";

/** Desktop app version — mirrors package.json (kept in sync with
 * tauri.conf.json + src-tauri/Cargo.toml at release time, see P9-8). */
export const APP_VERSION: string = pkg.version;

/** Bundle identifier — must match tauri.conf.json. */
export const APP_ID = "com.vantadb.desktop";
