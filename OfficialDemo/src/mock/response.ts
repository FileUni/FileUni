export interface DemoApiSuccess<T> {
  success: true;
  code: number;
  msg: string;
  data: T;
}

export interface DemoApiError {
  success: false;
  code: number;
  biz_code?: string | null;
  msg: string;
}

export const json = (body: unknown, init: ResponseInit = {}): Response => {
  const headers = new Headers(init.headers);
  if (!headers.has('content-type')) {
    headers.set('content-type', 'application/json; charset=utf-8');
  }
  return new Response(JSON.stringify(body), { ...init, headers });
};

export const ok = <T>(data: T, msg = 'OK', init: ResponseInit = {}): Response => {
  return json(
    {
      success: true,
      code: 200,
      msg,
      data,
    } satisfies DemoApiSuccess<T>,
    init,
  );
};

export const fail = (
  code: number,
  msg: string,
  bizCode: string | null = null,
  init: ResponseInit = {},
): Response => {
  const status = init.status ?? (code >= 50000 ? 500 : code >= 40300 ? 403 : code >= 40100 ? 401 : 400);
  return json(
    {
      success: false,
      code,
      biz_code: bizCode,
      msg,
    } satisfies DemoApiError,
    { ...init, status },
  );
};

export const noModificationResponse = (detail = 'This action is disabled in the official demo.') => {
  return fail(40301, detail, 'DEMO_READ_ONLY', { status: 403 });
};

export const demoUnsupportedWriteResponse = (
  detail = 'OfficialDemo is read-only. This action is intentionally disabled so the demo does not imply real data changes.',
) => {
  return fail(40308, detail, 'DEMO_WRITE_UNSUPPORTED', { status: 403 });
};
