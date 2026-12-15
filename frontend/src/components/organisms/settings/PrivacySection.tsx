import { useState } from "react";
import { deleteCurrentUser, logout } from "@/services/authService";
import { Button } from "@/components/ui/button";
import ConfirmDialog from "@/components/molecules/dialog/ConfirmDialog";

/** Privatsphäre: im MVP nur das Löschen des Kontos (Sichtbarkeit und Analytics-Schalter gibt es erst mit Gruppen bzw. Analyse, Phase 2). */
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
    <div>
      <h3 className="text-sm font-medium text-destructive">Konto löschen</h3>
      <p className="mt-1 text-sm text-muted-foreground">
        Löscht dein Konto und alle zugehörigen Daten unwiderruflich.
      </p>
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
          <Button variant="destructive" className="mt-3">
            Konto löschen
          </Button>
        }
      />
      {deleteError && (
        <p className="mt-2 text-sm text-destructive">{deleteError}</p>
      )}
    </div>
  );
}

export default PrivacySection;
