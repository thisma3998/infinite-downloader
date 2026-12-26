import { describe, expect, it } from 'vitest';
import { ago, clock, remaining, size, span } from '../src/core/text';

it('tailles', () => {
  expect([0, 1500, 2.54e6, 42.4e6, 1.84e9].map(size)).toEqual(['1 Ko', '2 Ko', '2,5 Mo', '42 Mo', '1,8 Go']);
});
it('durées', () => {
  expect([19, 187, 3723].map(clock)).toEqual(['0:19', '3:07', '1:02:03']);
  expect([0.2, 59, 61, 3720].map(remaining)).toEqual(['1 s', '59 s', '2 min', '1 h 2 min']);
});

describe('span', () => {
  it('arrondit à la minute', () => {
    expect([10, 750, 4440, 7200].map(span)).toEqual(['1 min', '13 min', '1 h 14', '2 h 00']);
  });
});

describe('ago', () => {
  const now = new Date(2026, 11, 26, 15, 0);
  it('parle comme on parle', () => {
    expect(ago(new Date(2026, 11, 26, 14, 2), now)).toBe("aujourd'hui à 14:02");
    expect(ago(new Date(2026, 11, 25, 23, 59), now)).toBe('hier à 23:59');
    expect(ago(new Date(2026, 11, 20, 8, 0), now)).toBe('il y a 6 jours');
  });
});
