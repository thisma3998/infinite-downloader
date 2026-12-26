import { expect, it } from 'vitest';
import { parseTime, readClip } from '../src/core/time';

it('lit les temps écrits à la main', () => {
  expect(['83', '1:23', ' 1:02:03,5 ', '0:00', '75:00'].map(parseTime)).toEqual([83, 83, 3723.5, 0, 4500]);
  expect(['', 'abc', '1:', ':5', '1:2:3:4', '-5', '1.5:00'].map(parseTime)).toEqual(Array(7).fill(null));
});
it('vérifie l\'extrait', () => {
  expect(readClip('0:10', '0:20', 60)).toEqual({ start: 10, end: 20 });
  expect(readClip('0:10', '1:01', 60.4)).toEqual({ start: 10, end: 60.4 });
  expect(readClip('0:20', '0:10', 60)).toContain('après le début');
  expect(readClip('0:10', '5:00', 60)).toContain('1 min 0 s');
  expect(readClip('x', '5:00', 60)).toContain('1:23');
});
