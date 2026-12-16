// Pixel letters on a 7-row grid; the R is the one from icon-512.png.
const LETTERS = [
  ["XXXX.", "X...X", "X...X", "XXXX.", "X.X..", "X..X.", "X...X"],
  [".....", ".....", ".XXX.", "X...X", "XXXXX", "X....", ".XXXX"],
  [".....", ".....", ".XXXX", "X....", "X....", "X....", ".XXXX"],
  [".....", ".....", "X...X", "X...X", "X...X", "X...X", ".XXXX"],
  ["....", "....", "X.XX", "XX..", "X...", "X...", "X..."],
];

function path(letters: string[][]) {
  let d = "";
  let left = 0;
  for (const rows of letters) {
    rows.forEach((row, y) => {
      [...row].forEach((cell, x) => {
        if (cell === "X") d += `M${left + x} ${y}h1v1h-1z`;
      });
    });
    left += rows[0].length + 1;
  }
  return { d, width: left - 1 };
}

const { d, width } = path(LETTERS);

function RecurLogo({ className }: { className?: string }) {
  return (
    <svg
      viewBox={`0 0 ${width} 7`}
      role="img"
      aria-label="Recur"
      fill="currentColor"
      shapeRendering="crispEdges"
      className={className}
    >
      <path d={d} />
    </svg>
  );
}

export default RecurLogo;
