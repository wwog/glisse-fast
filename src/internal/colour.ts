const colours = new Map<string, [number, number, number, number]>();
let swatch: CanvasRenderingContext2D | null | undefined;

// Canvas converts CSS colours to sRGB. WebKit can keep color(srgb ...) in
// fillStyle with 0–1 channels, whereas rgb(...) uses 0–255 channels.
export function parseColour(colour: string): [number, number, number, number] {
  let parsed = colours.get(colour);
  if (parsed) return parsed;
  if (swatch === undefined) {
    const canvas = document.createElement("canvas");
    canvas.width = canvas.height = 1;
    swatch = canvas.getContext("2d", { willReadFrequently: true });
  }
  const pen = swatch;
  if (!pen) return [0, 0, 0, 0];
  pen.clearRect(0, 0, 1, 1);
  pen.fillStyle = "#0000";
  pen.fillStyle = colour;
  pen.fillRect(0, 0, 1, 1);
  const [r = 0, g = 0, b = 0, a = 0] = pen.getImageData(0, 0, 1, 1).data;
  parsed = [r / 255, g / 255, b / 255, a / 255];
  if (colours.size > 64) colours.clear();
  colours.set(colour, parsed);
  return parsed;
}
