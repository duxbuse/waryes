import { parentPort, workerData } from 'node:worker_threads';
import { runMatch, type Match } from './match';

console.log = console.info = () => {};
for (const match of workerData as Match[]) parentPort!.postMessage(await runMatch(match));
