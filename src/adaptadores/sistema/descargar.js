const [, revision, esperado] = process.argv;
const respuesta = await fetch('https://codeload.github.com/PardalisEdu/escenario-engine/tar.gz/' + revision, {
  signal: AbortSignal.timeout(60000),
});
if (!respuesta.ok) throw new Error('GitHub respondió con HTTP ' + respuesta.status);
const datos = await respuesta.arrayBuffer();
const hash = new Bun.CryptoHasher('sha256').update(datos).digest('hex');
if (hash !== esperado) throw new Error('El archivo del motor no coincide con la revisión verificada.');
await new Bun.Archive(datos).extract('.');
