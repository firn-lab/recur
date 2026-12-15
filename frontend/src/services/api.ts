import axios from "axios";

const api = axios.create({
  baseURL: process.env.NEXT_PUBLIC_API_URL,
  timeout: 5000,
  headers: {
    "Content-Type": "application/json",
  },
});

type TokenProvider = () => Promise<string | null>;

let tokenProvider: TokenProvider | null = null;

/** Registriert, wie ein frisches Clerk-Session-Token geholt wird (vom AuthProvider gesetzt). Clerk-Tokens sind kurzlebig, deshalb wird bei jedem Request neu gefragt statt ein Token zu cachen; Clerk erneuert es bei Bedarf selbst. */
export function setTokenProvider(provider: TokenProvider | null): void {
  tokenProvider = provider;
}

// Das Backend prüft ausschliesslich den Authorization-Header (kein Cookie, daher
// auch kein CSRF-Schutz nötig).
api.interceptors.request.use(async (config) => {
  const token = await tokenProvider?.();
  if (token) {
    config.headers.Authorization = `Bearer ${token}`;
  }
  return config;
});

// Das Backend antwortet nie mit HTML. Kommt trotzdem eine HTML-Seite mit 2xx
// zurück (z.B. eine Coming-soon-Weiterleitung oder eine Login-Seite eines
// vorgeschalteten Proxys wie Cloudflare Access, der axios gefolgt ist), wäre
// response.data ein String statt JSON - Caller würden den als Task-Liste o.ä.
// weiterverwenden und crashen ("tasks.filter is not a function"). Deshalb
// hier als Fehler behandeln statt als Erfolg durchzureichen.
api.interceptors.response.use((response) => {
  const contentType = String(response.headers["content-type"] ?? "");
  if (contentType.includes("text/html")) {
    return Promise.reject(
      new Error("Unerwartete Antwort vom Server (HTML statt JSON)"),
    );
  }
  return response;
});

let sessionExpiredHandled = false;

// Ein 401 auf einem anderen Endpunkt als /auth/me (der Auth-Bootstrap-Check
// beim App-Start) heisst: das Token wurde trotz Clerk-Session abgelehnt. Dann
// über /logout abmelden, statt die App halb eingeloggt ohne Erklärung
// stehenzulassen (#145).
api.interceptors.response.use(undefined, (error) => {
  const url: string | undefined = error?.config?.url;
  if (
    error?.response?.status === 401 &&
    !url?.includes("/auth/me") &&
    !sessionExpiredHandled
  ) {
    sessionExpiredHandled = true;
    if (!["/login", "/logout"].includes(window.location.pathname)) {
      window.location.href = "/logout?reason=expired";
    }
  }
  return Promise.reject(error);
});

/** Ein 401 heisst hier immer "nicht (mehr) authentifiziert" - der axios-Interceptor oben behandelt bereits die globale Konsequenz (Redirect/Silent-Logout), ein Caller sollte dafür nie einen eigenen Error-Screen zeigen. */
export function isUnauthorized(err: unknown): boolean {
  return axios.isAxiosError(err) && err.response?.status === 401;
}

export default api;
