import { NextResponse, type NextRequest } from "next/server";
import { clerkMiddleware } from "@clerk/nextjs/server";

const BACKEND_PROXY_PREFIXES = ["/api"];
const COMING_SOON_PATH = "/coming-soon";
// The coming-soon page itself links to these - without this they'd redirect
// straight back to /coming-soon, making the links dead.
const COMING_SOON_ALLOWED_PATHS = new Set([
  COMING_SOON_PATH,
  "/impressum",
  "/datenschutz",
  "/agb",
]);
// next-pwa's generated service worker + manifest - must reach the browser
// as-is even in coming-soon mode, otherwise the SW registration fetches the
// coming-soon HTML instead of sw.js and gets stuck in a broken state.
const PWA_ASSET_PATTERN = /^\/(manifest\.json|icon\.svg|sw\.js|workbox-.*\.js|fallback-.*\.js|icons\/.*|screenshots\/.*|~offline)$/;

// next.config.ts's rewrites() is resolved once at `next build` time and its
// destination gets frozen into .next/routes-manifest.json - reading
// process.env.BACKEND_URL there only ever sees the *build* container's
// environment, never the one passed to `docker run`. This proxy runs as
// real server code on every request instead, so BACKEND_URL is read fresh
// at request time - the actual replacement for nginx's ${BACKEND_HOST}
// template substitution, not next.config.ts's rewrites().
function proxy(request: NextRequest) {
  const { pathname, search } = request.nextUrl;
  const isBackendRequest = BACKEND_PROXY_PREFIXES.some((prefix) =>
    pathname.startsWith(prefix),
  );

  // Backend calls must not be redirected to /coming-soon: axios follows the
  // redirect and gets the placeholder HTML back with a 200, which the
  // frontend then treats as a successful API response (e.g. an HTML string
  // as the task list -> "tasks.filter is not a function" crash). A plain
  // 503 lets the existing error handling treat it as "not logged in".
  if (process.env.COMING_SOON_MODE === "true" && isBackendRequest) {
    return NextResponse.json(
      { message: "Service unavailable" },
      { status: 503 },
    );
  }

  // www./main runs the same image as dev/prod with this env var set, so the
  // whole app stays behind a single placeholder route instead of shipping a
  // separate codebase for it.
  if (
    process.env.COMING_SOON_MODE === "true" &&
    !COMING_SOON_ALLOWED_PATHS.has(pathname) &&
    !PWA_ASSET_PATTERN.test(pathname)
  ) {
    return NextResponse.redirect(new URL(COMING_SOON_PATH, request.url));
  }

  if (!isBackendRequest) {
    return NextResponse.next();
  }

  const backend = process.env.BACKEND_URL ?? "http://localhost:8080";
  const url = new URL(pathname + search, backend);

  return NextResponse.rewrite(url);
}

// clerkMiddleware macht die Clerk-Session für den Server lesbar (Handshake in
// Dev-Instanzen) und ruft danach unsere bisherige Proxy-Logik auf.
export default clerkMiddleware((_auth, request) => proxy(request));

export const config = {
  // Broad on purpose: the coming-soon gate above needs to see every
  // navigation, not just the backend-proxy prefixes. Static assets/Next
  // internals are excluded since they're never gated and don't need the
  // backend-proxy check either.
  matcher: ["/((?!_next/static|_next/image|favicon.ico).*)"],
};
