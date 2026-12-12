// Bun ejecuta este archivo una sola vez. El proyecto y el motor comparten Three.js.
import { join, resolve } from 'node:path';

const [, motor, destino] = process.argv;
const generado = destino ? '' : await Bun.stdin.text();
const entrada = resolve(generado ? '__host_prueba.ts' : 'juego.ts');
const resultado = await Bun.build({
  entrypoints: [entrada],
  target: 'browser',
  minify: true,
  plugins: [{
    name: 'escenario',
    setup(build) {
      if (generado) {
        build.onResolve({ filter: /__host_prueba\.ts$/ }, () => ({ path: entrada }));
        build.onLoad({ filter: /__host_prueba\.ts$/ }, () => ({ contents: generado, loader: 'ts' }));
      }
      build.onResolve({ filter: /^@pardalis\/escenario-engine$/ }, () => ({
        path: join(motor, 'src/index.ts'),
      }));
      build.onResolve({ filter: /^three(\/|$)/ }, ({ path }) => ({ path: Bun.resolveSync(path, motor) }));
    },
  }],
});
if (resultado.outputs.length !== 1) throw new Error('Se esperaba un único archivo JS.');
await Bun.write(destino || Bun.stdout, resultado.outputs[0]);
