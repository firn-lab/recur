import { useNavigate } from "react-router-dom";

function LegalFooterLinks() {
  const navigate = useNavigate();

  return (
    <div className="mt-4 flex justify-center gap-3 text-xs text-muted-foreground">
      <button
        type="button"
        className="hover:text-foreground hover:underline"
        onClick={() => navigate("/impressum")}
      >
        Impressum
      </button>
      <span aria-hidden>·</span>
      <button
        type="button"
        className="hover:text-foreground hover:underline"
        onClick={() => navigate("/datenschutz")}
      >
        Datenschutz
      </button>
    </div>
  );
}

export default LegalFooterLinks;
