// Test-only: reads the files out of a zip whose entries are stored (not compressed), as the server's downloads are
// made. Written from the zip format itself, so the tests never import the server's own code.

/** [{ name, bytes }] for every stored entry in [buf]. */
export function unzipStored(buf) {
  const files = [];
  let at = 0;
  while (at + 30 <= buf.length && buf.readUInt32LE(at) === 0x04034b50) {
    const size = buf.readUInt32LE(at + 18);
    const nameLen = buf.readUInt16LE(at + 26);
    const extraLen = buf.readUInt16LE(at + 28);
    const start = at + 30 + nameLen + extraLen;
    files.push({ name: buf.subarray(at + 30, at + 30 + nameLen).toString('utf8'), bytes: buf.subarray(start, start + size) });
    at = start + size;
  }
  return files;
}
