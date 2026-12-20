import { afterEach, describe, expect, it, vi } from 'vitest';

import { api, patch, post, remove } from './api';

function response(
  status: number,
  body?: unknown,
  statusText = 'status'
): Response {
  return {
    status,
    ok: status >= 200 && status < 300,
    statusText,
    text: () => Promise.resolve(body === undefined ? '' : JSON.stringify(body)),
  } as Response;
}

afterEach(() => {
  vi.unstubAllGlobals();
});

describe('api client', () => {
  it('returns parsed JSON and sets content type for bodies', async () => {
    const fetchMock = vi.fn().mockResolvedValue(response(200, { ok: true }));
    vi.stubGlobal('fetch', fetchMock);

    await expect(post('/api/example', { value: 1 })).resolves.toEqual({
      ok: true,
    });
    const [url, init] = fetchMock.mock.calls[0] as [string, RequestInit];
    expect(url).toContain('/api/example');
    expect(init.method).toBe('POST');
    expect((init.headers as Headers).get('Content-Type')).toBe(
      'application/json'
    );
    expect(init.cache).toBe('no-store');
    expect(init.credentials).toBe('include');
  });

  it('preserves an existing content type and returns empty 204 responses', async () => {
    const fetchMock = vi.fn().mockResolvedValue(response(204));
    vi.stubGlobal('fetch', fetchMock);

    await expect(
      api('/api/empty', {
        method: 'POST',
        body: 'x',
        headers: { 'Content-Type': 'text/plain' },
      })
    ).resolves.toBeUndefined();
    const [, init] = fetchMock.mock.calls[0] as [string, RequestInit];
    expect((init.headers as Headers).get('Content-Type')).toBe('text/plain');
  });

  it('uses API error messages and HTTP fallback messages', async () => {
    vi.stubGlobal(
      'fetch',
      vi.fn().mockResolvedValue(response(400, { error: 'Bad input' }, 'Bad'))
    );
    await expect(api('/api/fail')).rejects.toThrow('Bad input');

    vi.stubGlobal(
      'fetch',
      vi.fn().mockResolvedValue(response(500, undefined, 'Broken'))
    );
    await expect(api('/api/fail')).rejects.toThrow('500 Broken');

    vi.stubGlobal(
      'fetch',
      vi.fn().mockResolvedValue(response(500, {}, 'Broken'))
    );
    await expect(api('/api/fail')).rejects.toThrow('500 Broken');
  });

  it('provides patch and remove helpers', async () => {
    const fetchMock = vi
      .fn()
      .mockResolvedValueOnce(response(200, { updated: true }))
      .mockResolvedValueOnce(response(204));
    vi.stubGlobal('fetch', fetchMock);

    await expect(patch('/api/item/1', { name: 'x' })).resolves.toEqual({
      updated: true,
    });
    await expect(remove('/api/item/1')).resolves.toBeUndefined();
    expect((fetchMock.mock.calls[0] as [string, RequestInit])[1].method).toBe(
      'PATCH'
    );
    expect((fetchMock.mock.calls[1] as [string, RequestInit])[1].method).toBe(
      'DELETE'
    );
  });

  it('lets the browser generate multipart boundaries for FormData', async () => {
    const fetchMock = vi.fn().mockResolvedValue(response(200, { ok: true }));
    vi.stubGlobal('fetch', fetchMock);
    const form = new FormData();
    form.append('file', new File(['x'], 'spec.txt'));

    await api('/api/upload', { method: 'POST', body: form });
    const [, init] = fetchMock.mock.calls[0] as [string, RequestInit];
    expect((init.headers as Headers).has('Content-Type')).toBe(false);
    expect(init.body).toBe(form);
  });

});
