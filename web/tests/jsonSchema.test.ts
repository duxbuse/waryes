import { expect, it } from 'bun:test';
import { registerJsonChecks } from './jsonChecks';

registerJsonChecks(it, expect);
