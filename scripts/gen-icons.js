// One-off icon generator: builds build/icon.ico, build/icon.icns, and a
// favicon set from the real Reclaim mark in reclaim_favicon/, replacing
// the generic Electron/React placeholder icon. Run with `npm run icons`.
const path = require('node:path');
const fs = require('node:fs');
const icongen = require('icon-gen');

const SRC_SVG = path.join(__dirname, '../reclaim_favicon/reclaim_32_favicon_default.svg');
const OUT_DIR = path.join(__dirname, '../build');
const FAVICON_DIR = path.join(__dirname, '../public');

async function main() {
  if (!fs.existsSync(SRC_SVG)) {
    throw new Error(`Source SVG not found: ${SRC_SVG}`);
  }
  fs.mkdirSync(OUT_DIR, { recursive: true });
  fs.mkdirSync(FAVICON_DIR, { recursive: true });

  await icongen(SRC_SVG, OUT_DIR, {
    report: true,
    ico: { name: 'icon', sizes: [16, 24, 32, 48, 64, 128, 256] },
    icns: { name: 'icon', sizes: [16, 32, 64, 128, 256, 512, 1024] },
  });

  const favResult = await icongen(SRC_SVG, FAVICON_DIR, {
    report: true,
    favicon: { name: 'favicon', ico: true, icns: false, png: false },
  });

  // icon-gen's favicon mode also renders a fixed set of apple-touch-icon PNG
  // sizes we don't use anywhere — only favicon.ico is linked from index.html.
  for (const file of favResult) {
    if (path.extname(file) === '.png') fs.rmSync(file, { force: true });
  }

  console.log('Icons generated in build/ and public/');
}

main().catch((err) => {
  console.error(err);
  process.exit(1);
});
