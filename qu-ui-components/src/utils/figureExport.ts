/** Saving a collection of figures, in the format the destination wants.
 *
 * The formats are not interchangeable and the choice is not cosmetic:
 *
 *   - **LaTeX** takes TikZ or PDF (EPS in older workflows). TikZ is set by
 *     LaTeX itself, so its type matches the document exactly -- same font,
 *     same size, same maths -- which no exported image can promise.
 *   - **Word** takes SVG or PNG. SVG stays sharp at any zoom; PNG is the
 *     safe fallback for anything that mishandles vector.
 *
 * Only SVG and PNG can be produced from what the panel already holds. PDF
 * and TikZ have to come from the engine, because they are rendered, not
 * converted -- so those are offered as a script line to add rather than
 * pretended into existence here.
 */
export type FigureFormat = "svg" | "png" | "pdf" | "tikz";

export const FIGURE_FORMATS: { id: FigureFormat; label: string; hint: string; fromPanel: boolean }[] = [
  { id: "svg", label: "SVG", hint: "Word, web — sharp at any size", fromPanel: true },
  { id: "png", label: "PNG", hint: "Word, slides — safe everywhere", fromPanel: true },
  { id: "pdf", label: "PDF", hint: "LaTeX — vector, embeds cleanly", fromPanel: false },
  { id: "tikz", label: "TikZ", hint: "LaTeX — typeset by LaTeX, matches the document", fromPanel: false },
];

/** Rasterize an SVG data URI to a PNG one, at a scale factor.
 *
 * `scale` exists because a figure saved for print needs more pixels than
 * the screen has: journals ask for 600-1200 dpi on line art, and a 1:1
 * raster of a screen-sized figure is nowhere near that.
 */
export async function svgToPng(dataUri: string, scale = 3): Promise<string> {
  if (!dataUri.startsWith("data:image/svg+xml")) return dataUri;
  const img = new Image();
  await new Promise<void>((resolve, reject) => {
    img.onload = () => resolve();
    img.onerror = () => reject(new Error("could not decode the figure"));
    img.src = dataUri;
  });
  const canvas = document.createElement("canvas");
  const size = pngSize(img.naturalWidth || 900, img.naturalHeight || 600, scale);
  canvas.width = size.width;
  canvas.height = size.height;
  const ctx = canvas.getContext("2d");
  if (!ctx) throw new Error("no 2D canvas available");
  // Figures are drawn on white; without this a transparent SVG ground
  // rasterizes to black wherever the page would have shown through.
  ctx.fillStyle = "#ffffff";
  ctx.fillRect(0, 0, canvas.width, canvas.height);
  ctx.drawImage(img, 0, 0, canvas.width, canvas.height);
  const png = canvas.toDataURL("image/png");
  if (!png.startsWith("data:image/png")) throw new Error("the figure is too large for a PNG: save it as SVG or PDF");
  return png;
}

/** The browser's largest canvas: beyond it a drawing silently comes out
 *  empty. */
const MAX_SIDE = 16384;
const MAX_AREA = 200_000_000;

/** Pixels of a PNG at `scale` times the figure's size, or as near to it as a
 *  canvas can hold. */
export function pngSize(width: number, height: number, scale: number): { width: number; height: number } {
  const fit = Math.min(scale, MAX_SIDE / width, MAX_SIDE / height, Math.sqrt(MAX_AREA / (width * height)));
  return { width: Math.max(1, Math.floor(width * fit)), height: Math.max(1, Math.floor(height * fit)) };
}

/** Turn the panel's collection into files ready for `save_figures`. */
export async function buildFigureFiles(
  images: string[],
  format: Extract<FigureFormat, "svg" | "png">,
  prefix = "figure",
): Promise<{ name: string; data_uri: string }[]> {
  const out: { name: string; data_uri: string }[] = [];
  for (const [i, src] of images.entries()) {
    // 1-based and zero-padded, so a directory listing sorts the way the
    // figures were produced rather than 1, 10, 11, 2.
    const n = String(i + 1).padStart(2, "0");
    out.push({
      name: `${prefix}-${n}.${format}`,
      data_uri: format === "png" ? await svgToPng(src) : src,
    });
  }
  return out;
}

/** The Qu lines that would save this collection in an engine-only format.
 *
 * Offered instead of a silent no-op: PDF and TikZ are rendered by the
 * engine from the figure's own draw operations, not converted from an
 * image, which is exactly why they are worth using for LaTeX.
 */
export function engineSaveSnippet(format: Extract<FigureFormat, "pdf" | "tikz">, count: number): string {
  const lines = [`# add before each figure is finished, then re-run`];
  for (let i = 1; i <= Math.max(count, 1); i++) {
    lines.push(`savefig("figure-${String(i).padStart(2, "0")}.${format}")`);
  }
  return lines.join("\n");
}

/** The formats of the "Export as" menu: the ones the engine writes for a
 *  whole figure, and PNG, which is made from the picture on screen because
 *  the engine cannot rasterize a figure. Word is not a format -- see
 *  `WORD_HINT`. */
export type ExportAs = "svg" | "png" | "html" | "tikz" | "pdf" | "qufig";

export const EXPORT_AS: { id: ExportAs; label: string; ext: string; hint: string }[] = [
  { id: "svg", label: "SVG", ext: "svg", hint: "Vector image, sharp at any size" },
  { id: "png", label: "PNG", ext: "png", hint: "Pixel image at three times the figure's size" },
  { id: "html", label: "HTML page", ext: "html", hint: "Self-contained page for a browser" },
  { id: "tikz", label: "LaTeX (TikZ)", ext: "tikz", hint: "Typeset by LaTeX, matches the document font" },
  { id: "pdf", label: "PDF", ext: "pdf", hint: "Vector PDF, embeds cleanly in LaTeX" },
  // Not a picture: the whole figure (data, styles, axes, theme), which the
  // engine's `load_figure` reopens for editing. Written by the engine, like
  // HTML, TikZ and PDF.
  { id: "qufig", label: "Qu figure (.qufig)", ext: "qufig", hint: "Editable: reopen it later with Open figure or load_figure()" },
];

export const WORD_HINT = "For Word, insert the SVG or the PDF (recent versions of Word accept both).";

/** File name for figure `index` (0-based) of `count` in a format. A single
 *  figure is just `figure.<ext>`; several are numbered and zero-padded so a
 *  directory sorts them the way they were drawn. */
export function exportFileName(format: ExportAs, index: number, count: number, prefix = "figure"): string {
  const ext = EXPORT_AS.find((f) => f.id === format)?.ext ?? format;
  if (count <= 1) return `${prefix}.${ext}`;
  return `${prefix}-${String(index + 1).padStart(2, "0")}.${ext}`;
}

/** The Qu line that reopens a saved `.qufig`: `load_figure("<path>")`.
 *
 *  A Qu string literal is not a raw string, so the path is escaped the way
 *  the engine reads it: `{` and `}` are doubled (they start interpolation,
 *  in single and double quotes alike), `"` is backslashed, and the
 *  backslashes of a Windows path become `/` (which Windows accepts) because
 *  a lone `\` before some letters is an escape. Throws for an empty path. */
export function loadFigureCall(path: string): string {
  if (!path.trim()) throw new Error("no figure file chosen");
  const windows = /^[A-Za-z]:[\\/]/.test(path) || path.startsWith("\\\\");
  let p = windows ? path.replace(/\\/g, "/") : path;
  p = p.replace(/\{/g, "{{").replace(/\}/g, "}}").replace(/"/g, '\\"');
  return `load_figure("${p}")`;
}

/** True when a path names a Qu figure file (`.qufig`, any case). */
export function isQufigPath(path: string): boolean {
  return /\.qufig$/i.test(path.trim());
}
