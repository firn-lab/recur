import api from "./api";
import type { UserResponse } from "../types/auth";

export async function getCurrentUser(): Promise<UserResponse> {
  return await api
    .get("/auth/me")
    .then((response) => response.data as UserResponse)
    .catch((error) => {
      throw new Error(
        error?.response?.data?.message ?? "Fehler beim Laden der Benutzerdaten",
      );
    });
}

/** Meldet über die /logout-Seite ab (dort beendet Clerk die Session). */
export function logout(): void {
  window.location.href = "/logout";
}

export function patchUser(user: Partial<UserResponse>): Promise<UserResponse> {
  return api
    .patch("/auth/me", user)
    .then((response) => response.data as UserResponse)
    .catch((error) => {
      throw new Error(
        error?.response?.data?.message ??
          "Fehler beim Aktualisieren des Benutzers",
      );
    });
}

export function deleteCurrentUser(): Promise<void> {
  return api
    .delete("/auth/me")
    .then(() => undefined)
    .catch((error) => {
      throw new Error(
        error?.response?.data?.message ?? "Fehler beim Löschen des Kontos",
      );
    });
}
