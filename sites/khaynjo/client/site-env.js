// Which services this page uses (rule: sites/_shared/client/dev-mode.js). A page on this site's
// own production hosts below uses only production; any other host — this machine, the LAN,
// anything unexpected — is a local page and uses only this site's local stack, never production.
// A new production domain must be added to SITE.productionHosts. Ports must match scripts/dev-stack.sh (khaynjo).
import { authEmulatorOrigin, cloudApiBase, isLocalPage } from "../../_shared/client/dev-mode.js";

export const SITE = { productionHosts: ["khaynjo.com", "www.khaynjo.com"], firebaseProject: "khaynjo-2b2a2" };
export const LOCAL_DEV = isLocalPage(SITE);
export const AUTH_EMULATOR = authEmulatorOrigin(SITE, 9112);
export const CLOUD_API_BASE = cloudApiBase(SITE, "https://api.khaynjo.com", 18080);
