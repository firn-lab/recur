/** Antwort von `GET /api/auth/me` (Profil kommt aus Google/Clerk, siehe Rust-Backend `users.rs`). */
export type UserResponse = {
  id: string;
  email: string;
  firstName: string;
  lastName: string | null;
  avatarUrl: string | null;
};
