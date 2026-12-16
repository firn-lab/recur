import { useRef, useState } from "react";
import { useFormik } from "formik";
import * as yup from "yup";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Upload } from "@/components/ui/icons";
import SettingsCard from "@/components/atoms/SettingsCard/SettingsCard";
import UserAvatar from "@/components/atoms/UserAvatar";
import LoadingButton from "@/components/atoms/loading/LoadingButton";
import { useAuth } from "@/contexts/AuthContext";
import useProfileImage, { PROFILE_IMAGE_TYPES } from "@/hooks/useProfileImage";
import { patchUser } from "@/services/authService";

const validationSchema = yup.object({
  firstName: yup.string().required("Vorname ist erforderlich"),
  lastName: yup.string().required("Nachname ist erforderlich"),
});

const inputClass =
  "h-[42px] rounded-[12px] border-border bg-inset px-3 text-sm dark:bg-inset";
const labelClass = "flex flex-col gap-1.5 text-[13px] font-medium";

function ProfileSection() {
  const { user, updateUser } = useAuth();
  const image = useProfileImage();
  const fileInput = useRef<HTMLInputElement>(null);
  const [error, setError] = useState<string | null>(null);

  const form = useFormik({
    enableReinitialize: true,
    initialValues: {
      firstName: user?.firstName ?? "",
      lastName: user?.lastName ?? "",
    },
    validationSchema,
    onSubmit: async (values) => {
      if (!user) return;
      setError(null);
      try {
        // PATCH ersetzt auch den Avatar, darum den bestehenden beibehalten.
        updateUser(await patchUser({ ...values, avatarUrl: user.avatarUrl }));
      } catch (err) {
        setError(
          err instanceof Error ? err.message : "Speichern fehlgeschlagen",
        );
      }
    },
  });

  if (!user) return null;

  const field = (name: "firstName" | "lastName", label: string) => (
    <label className={labelClass}>
      {label}
      <Input
        className={inputClass}
        {...form.getFieldProps(name)}
        disabled={form.isSubmitting}
        aria-invalid={!!form.touched[name] && !!form.errors[name]}
      />
      {form.touched[name] && form.errors[name] && (
        <span className="text-xs font-normal text-destructive">
          {form.errors[name]}
        </span>
      )}
    </label>
  );

  return (
    <SettingsCard id="profile" className="gap-5">
      <h2 className="text-base font-semibold max-md:sr-only">Profil</h2>
      <div className="flex items-center gap-4">
        <UserAvatar
          user={user}
          className="size-[72px] after:hidden *:data-[slot=avatar-fallback]:bg-primary *:data-[slot=avatar-fallback]:text-2xl *:data-[slot=avatar-fallback]:font-semibold *:data-[slot=avatar-fallback]:text-primary-foreground"
        />
        <div className="flex min-w-0 flex-col gap-2">
          <div className="flex flex-wrap gap-2">
            <LoadingButton
              type="button"
              className="h-[38px] gap-2 rounded-[12px] px-4 text-[13px] font-semibold"
              loading={image.uploading}
              onClick={() => fileInput.current?.click()}
            >
              {!image.uploading && <Upload className="size-[15px]" />}
              Bild hochladen
            </LoadingButton>
            <Button
              type="button"
              variant="outline"
              className="h-[38px] rounded-[12px] border-border bg-transparent px-4 text-[13px] font-semibold dark:border-border dark:bg-transparent"
              disabled={image.uploading || !user.avatarUrl}
              onClick={() => image.change(null)}
            >
              Entfernen
            </Button>
          </div>
          <span className="text-xs text-muted-foreground">
            JPG, PNG oder WebP, maximal 5 MB
          </span>
          {image.error && (
            <span role="alert" className="text-xs text-destructive">
              {image.error}
            </span>
          )}
          <input
            ref={fileInput}
            type="file"
            accept={PROFILE_IMAGE_TYPES.join(",")}
            className="hidden"
            onChange={(e) => {
              const file = e.target.files?.[0];
              e.target.value = "";
              if (file) image.change(file);
            }}
          />
        </div>
      </div>
      <form className="flex flex-col gap-5" onSubmit={form.handleSubmit}>
        <div className="grid gap-4 md:grid-cols-2">
          {field("firstName", "Vorname")}
          {field("lastName", "Nachname")}
        </div>
        <label className={labelClass}>
          E-Mail
          <Input className={inputClass} value={user.email} disabled readOnly />
          <span className="text-xs font-normal text-muted-foreground">
            Wird über dein Anmeldekonto verwaltet.
          </span>
        </label>
        {error && (
          <p role="alert" className="text-sm text-destructive">
            {error}
          </p>
        )}
        <div>
          <LoadingButton
            type="submit"
            className="h-[42px] rounded-[12px] px-5 text-sm font-semibold"
            loading={form.isSubmitting}
            disabled={!form.dirty}
          >
            Speichern
          </LoadingButton>
        </div>
      </form>
    </SettingsCard>
  );
}

export default ProfileSection;
