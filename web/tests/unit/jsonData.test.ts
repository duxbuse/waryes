import { expect, it } from 'vitest';
import { registerJsonChecks } from '../jsonChecks';

registerJsonChecks(it, expect);
