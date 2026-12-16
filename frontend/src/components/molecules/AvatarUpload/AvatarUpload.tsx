import { useRef, useState } from "react";
import type { ChangeEvent } from "react";
import { useUser } from "@clerk/nextjs";
import { Camera } from "lucide-react";
import type { UserResponse } from "@/types/auth";
import { Button } from "@/components/ui/button";
import UserAvatar from "@/components/atoms/UserAvatar";
import { showErrorToast } from "@/lib/toast";

const MAX_BYTES = 10 * 1024 * 1024;

type AvatarUploadProps = {
  user: Pick<UserResponse, "firstName" | "lastName" | "avatarUrl">;
  onChange: (url: string) => void;
  disabled?: boolean;
};

function AvatarUpload({ user, onChange, disabled }: AvatarUploadProps) {
  const { user: clerkUser } = useUser();
  const inputRef = useRef<HTMLInputElement>(null);
  const [uploading, setUploading] = useState(false);

  const handleFile = async (event: ChangeEvent<HTMLInputElement>) => {
    const file = event.target.files?.[0];
    event.target.value = "";
    if (!file || !clerkUser) return;
    if (!file.type.startsWith("image/") || file.size > MAX_BYTES) {
      showErrorToast("Bitte ein Bild bis 10 MB wählen");
      return;
    }
    setUploading(true);
    try {
      const resource = await clerkUser.setProfileImage({ file });
      onChange(resource.publicUrl ?? clerkUser.imageUrl);
    } catch {
      showErrorToast("Bild konnte nicht hochgeladen werden");
    } finally {
      setUploading(false);
    }
  };

  return (
    <div className="flex items-center gap-4">
      <UserAvatar user={user} className="h-16 w-16" />
      <input
        ref={inputRef}
        type="file"
        accept="image/*"
        className="hidden"
        onChange={handleFile}
      />
      <Button
        type="button"
        variant="outline"
        disabled={disabled || uploading || !clerkUser}
        onClick={() => inputRef.current?.click()}
      >
        <Camera />
        {uploading ? "Lädt hoch…" : "Bild ändern"}
      </Button>
    </div>
  );
}

export default AvatarUpload;
