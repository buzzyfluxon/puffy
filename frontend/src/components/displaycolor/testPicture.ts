const SKIN = ['#f6d5c0', '#e8b89a', '#d29a75', '#b07852', '#8a5636', '#5a3522'];
const BARS = ['#c00000', '#c0c000', '#00c000', '#00c0c0', '#0000c0', '#c000c0', '#ff0000', '#ff8000', '#00a0ff', '#8000ff'];

export function paintTestPicture(context: CanvasRenderingContext2D, width: number, height: number): void {
  const fill = (color: string | CanvasGradient, x: number, y: number, w: number, h: number) => {
    context.fillStyle = color;
    context.fillRect(x, y, w, h);
  };
  const gradient = (x0: number, y0: number, x1: number, y1: number, stops: [number, string][]) => {
    const g = context.createLinearGradient(x0, y0, x1, y1);
    stops.forEach(([at, color]) => g.addColorStop(at, color));
    return g;
  };
  const scene = height * 0.56;
  fill(gradient(0, 0, 0, scene, [[0, '#1f5fb8'], [0.55, '#6fb1ee'], [0.82, '#f6d9a8'], [1, '#f2a760']]), 0, 0, width, scene);
  context.fillStyle = '#fff3d0';
  context.beginPath();
  context.arc(width * 0.76, scene * 0.56, height * 0.055, 0, Math.PI * 2);
  context.fill();
  const hill = (color: string, base: number, rise: number, shift: number) => {
    context.fillStyle = color;
    context.beginPath();
    context.moveTo(0, scene);
    for (let x = 0; x <= width; x += 8) context.lineTo(x, scene - base - rise * (1 + Math.sin(x / (width / 9) + shift)));
    context.lineTo(width, scene);
    context.fill();
  };
  hill('#39684a', height * 0.05, height * 0.05, 1);
  hill('#14261b', 0, height * 0.028, 4);
  const face = width / SKIN.length;
  SKIN.forEach((color, i) => fill(color, i * face, scene, Math.ceil(face), height * 0.16));
  const grey = height * 0.72;
  for (let i = 0; i < 16; i += 1) fill(`rgb(${i * 17}, ${i * 17}, ${i * 17})`, (i * width) / 16, grey, Math.ceil(width / 16), height * 0.08);
  fill(gradient(0, 0, width, 0, [[0, '#000000'], [1, '#ffffff']]), 0, grey + height * 0.08, width, height * 0.06);
  for (let i = 0; i < 8; i += 1) {
    fill(`rgb(${i * 5}, ${i * 5}, ${i * 5})`, (i * width) / 16, grey + height * 0.14, Math.ceil(width / 16), height * 0.05);
    fill(`rgb(${220 + i * 5}, ${220 + i * 5}, ${220 + i * 5})`, width / 2 + (i * width) / 16, grey + height * 0.14, Math.ceil(width / 16), height * 0.05);
  }
  const bar = width / BARS.length;
  BARS.forEach((color, i) => fill(color, i * bar, height * 0.91, Math.ceil(bar), height * 0.09));
}
