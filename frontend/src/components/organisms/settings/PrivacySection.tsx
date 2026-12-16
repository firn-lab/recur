import { useState } from "react";
import { deleteCurrentUser, logout } from "@/services/authService";
import { Button } from "@/components/ui/button";
import SettingsCard from "@/components/atoms/SettingsCard/SettingsCard";
import ConfirmDialog from "@/components/molecules/dialog/ConfirmDialog";

function PrivacySection() {
  const [deleteError, setDeleteError] = useState<string | null>(null);
  const [confirmDeleteOpen, setConfirmDeleteOpen] = useState(false);
  const [deleting, setDeleting] = useState(false);

  const handleDeleteAccount = async () => {
    setDeleteError(null);
    setDeleting(true);
    try {
      await deleteCurrentUser();
      logout();
    } catch (error) {
      setDeleteError(
        error instanceof Error
          ? error.message
          : "Unbekannter Fehler beim Löschen des Kontos",
      );
      setDeleting(false);
    }
  };

  return (
    <SettingsCard id="account">
      <h2 className="text-base font-semibold max-md:sr-only">Konto</h2>
      <div className="flex flex-wrap gap-2">
        <Button
          variant="outline"
          className="h-[42px] rounded-[12px] border-border bg-inset px-[18px] text-sm font-semibold dark:border-border dark:bg-inset"
          onClick={logout}
        >
          Abmelden
        </Button>
        <ConfirmDialog
          severity="high"
          question="Konto löschen"
          description="Bist du sicher, dass du dein Konto löschen möchtest? Dies kann nicht rückgängig gemacht werden."
          open={confirmDeleteOpen}
          onOpenChange={setConfirmDeleteOpen}
          onConfirm={handleDeleteAccount}
          confirmText="Löschen"
          cancelText="Abbrechen"
          loading={deleting}
          trigger={
            <Button
              variant="outline"
              className="h-[42px] rounded-[12px] border-transparent bg-transparent px-4 text-sm font-semibold text-destructive hover:bg-destructive/10 hover:text-destructive dark:border-transparent dark:bg-transparent dark:hover:bg-destructive/10"
            >
              Konto löschen
            </Button>
          }
        />
      </div>
      <span className="text-[13px] text-muted-foreground">
        Beim Löschen werden dein Profil, alle Aufgaben und dein Bild
        unwiderruflich entfernt.
      </span>
      {deleteError && <p className="text-sm text-destructive">{deleteError}</p>}
    </SettingsCard>
  );
}

export default PrivacySection;
