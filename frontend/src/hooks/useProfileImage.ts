import { useState } from "react";
import { useUser } from "@clerk/nextjs";
import { useAuth } from "@/contexts/AuthContext";
import { patchUser } from "@/services/authService";
import { showToast } from "@/lib/toast";

export const PROFILE_IMAGE_TYPES = ["image/jpeg", "image/png", "image/webp"];
const MAX_BYTES = 5 * 1024 * 1024;

export default function useProfileImage() {
  const { user: clerkUser } = useUser();
  const { user, updateUser } = useAuth();
  const [uploading, setUploading] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const change = async (file: File | null) => {
    if (!clerkUser || !user) return;
    setError(null);
    if (file && !PROFILE_IMAGE_TYPES.includes(file.type)) {
      setError("Bitte ein JPG, PNG oder WebP wählen.");
      return;
    }
    if (file && file.size > MAX_BYTES) {
      setError("Das Bild darf maximal 5 MB gross sein.");
      return;
    }
    setUploading(true);
    try {
      await clerkUser.setProfileImage({ file });
      const fresh = await clerkUser.reload();
      // PATCH ersetzt Name und Avatar zusammen, darum die Namen mitschicken.
      updateUser(
        await patchUser({
          firstName: user.firstName,
          lastName: user.lastName,
          avatarUrl: file ? fresh.imageUrl : null,
        }),
      );
      showToast(file ? "Profilbild gespeichert" : "Profilbild entfernt");
    } catch (err) {
      console.error("Error updating profile image:", err);
      setError("Das Profilbild konnte nicht gespeichert werden.");
    } finally {
      setUploading(false);
    }
  };

  return { change, uploading, error };
}
