const $ = (s) => document.querySelector(s);
const labels = Array.from(document.querySelectorAll("[data-zh]"), (node) => [
  node,
  node.textContent,
]);
function translate() {
  const zh = new URLSearchParams(location.search).get("lang") === "zh";
  document.documentElement.lang = zh ? "zh" : "en";
  $("#lang").textContent = zh ? "EN" : "中文";
  for (const [node, en] of labels) node.textContent = zh ? node.dataset.zh : en;
  $("#guard-doc").href =
    "https://github.com/JimmyWangJimmy/AOS/" +
    (zh ? "blob/main/guard/README.zh-CN.md" : "tree/main/guard");
  document.title = zh ? "AOS — Agent 与 Guard" : "AOS — Agent and Guard";
}
$("#lang").onclick = () => {
  const u = new URL(location.href);
  if (u.searchParams.get("lang") === "zh") u.searchParams.delete("lang");
  else u.searchParams.set("lang", "zh");
  history.replaceState(null, "", u);
  translate();
};
translate();
$("#copy").onclick = async () => {
  const code = $("code");
  try {
    await navigator.clipboard.writeText(code.textContent);
    $("#copy").textContent = "✓";
  } catch {
    const r = document.createRange();
    r.selectNodeContents(code);
    const selection = getSelection();
    selection.removeAllRanges();
    selection.addRange(r);
  }
  setTimeout(translate, 1500);
};
// Rotating family of ellipses. The packet stops at the inner ring.
const canvas = $("canvas"),
  ctx = canvas.getContext("2d");
const reduced = matchMedia("(prefers-reduced-motion:reduce)");
let w,
  h,
  active = true,
  frame;
function draw(now) {
  const mobile = w <= 800,
    t = reduced.matches ? 2.35 : now * 0.001;
  const r = mobile ? Math.min(185, w * 0.3) : Math.min(h * 0.395, w * 0.207);
  const x = mobile ? w * 0.51 : w * 0.744,
    y =
      (mobile ? h - 1.13 * r - 28 : h * 0.48) + Math.min(scrollY, 500) * 0.048;
  ctx.clearRect(0, 0, w, h);
  ctx.save();
  ctx.translate(x, y);
  const gradient = ctx.createRadialGradient(0, 0, 0, 0, 0, 1.6 * r);
  gradient.addColorStop(0, "#0b1d16");
  gradient.addColorStop(0.54, "#113c26");
  gradient.addColorStop(1, "#080e0d00");
  ctx.fillStyle = gradient;
  ctx.fillRect(-2 * r, -2 * r, 4 * r, 4 * r);
  for (let i = 0; i < 112; i++) {
    const a = (i * Math.PI) / 112,
      b = t * 0.23 + a * 3;
    ctx.strokeStyle =
      "rgba(120,255,167," + (0.28 + 0.23 * Math.cos(2 * a + t * 0.42)) + ")";
    ctx.lineWidth = 0.85;
    ctx.beginPath();
    ctx.ellipse(
      0.09 * r * Math.cos(b),
      0.09 * r * Math.sin(b),
      r * (0.88 + 0.105 * Math.cos(b)),
      r * (0.47 + 0.105 * Math.sin(b)),
      a + t * 0.054,
      0,
      Math.PI * 2,
    );
    ctx.stroke();
  }
  ctx.rotate(-0.33);
  const u = Math.min(1, (t % 3.6) / 1.65);
  const start = 1.57 * r,
    stop = start - (start - 0.51 * r) * u;
  const trail = ctx.createLinearGradient(stop, 0, start + 0.1, 0);
  trail.addColorStop(0, "#ff776d");
  trail.addColorStop(1, "#ff786600");
  ctx.strokeStyle = trail;
  ctx.lineWidth = 2;
  ctx.beginPath();
  ctx.moveTo(start, 0);
  ctx.lineTo(stop, 0);
  ctx.stroke();
  ctx.fillStyle = "#ff796f";
  ctx.shadowColor = "#ff625a";
  ctx.shadowBlur = 14;
  ctx.beginPath();
  ctx.arc(stop, 0, 5, 0, Math.PI * 2);
  ctx.fill();
  if (u === 1) {
    ctx.strokeStyle = "#ff8c7a";
    ctx.beginPath();
    ctx.moveTo(stop - 7, -14);
    ctx.lineTo(stop - 7, 14);
    ctx.stroke();
  }
  ctx.restore();
  if (active && !reduced.matches) frame = requestAnimationFrame(draw);
}
function resize() {
  w = canvas.clientWidth;
  h = canvas.clientHeight;
  const scale = Math.min(devicePixelRatio, 2);
  canvas.width = w * scale;
  canvas.height = h * scale;
  ctx.setTransform(scale, 0, 0, scale, 0, 0);
  cancelAnimationFrame(frame);
  draw(performance.now());
}
new ResizeObserver(resize).observe(canvas);
new IntersectionObserver(([entry]) => {
  active = entry.isIntersecting;
  resize();
}).observe(canvas);
reduced.addEventListener("change", resize);
$(".watch").addEventListener("click", () => {
  $("video")
    .play()
    .catch(() => {});
});
