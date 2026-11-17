const fs = require('node:fs/promises');
const path = require('node:path');
const postcss = require('postcss');
const tailwind = require('@tailwindcss/postcss');

async function build() {
  const root = path.resolve(__dirname, '..');
  const input = path.join(root, 'assets/tailwind.input.css');
  const output = path.join(root, 'assets/tailwind.css');
  const source = await fs.readFile(input, 'utf8');
  const result = await postcss([
    tailwind({ base: root, optimize: { minify: true } }),
  ]).process(source, { from: input, to: output, map: false });
  await fs.writeFile(output, result.css);
}

build().catch(error => {
  console.error(error);
  process.exitCode = 1;
});
