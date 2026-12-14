// Run after vite build. Count static modulepreloads as part of the cold start.
import { readFileSync, readdirSync } from 'node:fs';
import { resolve } from 'node:path';
import { gzipSync } from 'node:zlib';
import { strict as assert } from 'node:assert';

const dist = resolve(process.argv[2] ?? 'dist');
const html = readFileSync(resolve(dist, 'index.html'), 'utf8');
const entry = new Set([...html.matchAll(/(?:src|href)="\/assets\/([^"]+\.js)"/g)].map(match => match[1]));
const files = readdirSync(resolve(dist, 'assets')).filter(name => name.endsWith('.js'));
const chunks = files.map(name => {
  const bytes = readFileSync(resolve(dist, 'assets', name));
  return { name, bytes: bytes.length, gzip: gzipSync(bytes).length, startup: entry.has(name) };
});
const sum = (list, key) => list.reduce((total, chunk) => total + chunk[key], 0);
const startup = chunks.filter(chunk => chunk.startup);
console.table(chunks.sort((a,b) => b.bytes - a.bytes));
console.log('Startup JS bytes', sum(startup, 'bytes'), 'gzip', sum(startup, 'gzip'));
console.log('Total JS bytes', sum(chunks, 'bytes'), 'gzip', sum(chunks, 'gzip'));
assert(startup.length > 0, 'No application entry found');
assert(sum(startup, 'gzip') < 7500, 'Main menu loads too much JavaScript');
assert(chunks.every(chunk => chunk.bytes < 500000), 'A chunk exceeds 500 kB');
assert(sum(chunks, 'bytes') < 1800000 && sum(chunks, 'gzip') < 525000, 'Check for duplicated worker dependencies');
