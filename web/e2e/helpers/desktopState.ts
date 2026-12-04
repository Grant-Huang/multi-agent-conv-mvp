import type { APIRequestContext } from '@playwright/test';

/**
 * 把桌面共享状态恢复到干净起点（#605）。
 * 所有 spec 共用同一个服务端与数据库：前面的用例注入的提醒留在服务端（不随夹具重置清空），
 * 窄屏下提醒浮层会盖住首页卡片和发送按钮，使后面的用例点不到（UX01-I6 / ADLAYOUT-CHU7 / MOBILE 的真实原因）。
 * 因此每个用例开始前：重置首页夹具、删除全部提醒、取消静音。
 */
export async function resetDesktopState(request: APIRequestContext): Promise<void> {
  await request.post('/api/desktop/v1/snapshot/fixture/reset');
  const cur = await (await request.get('/api/desktop/v1/attention')).json();
  for (const it of cur?.items ?? []) {
    await request.delete(`/api/desktop/v1/attention/${encodeURIComponent(it.id)}`);
  }
  await request.post('/api/desktop/v1/attention/mute', { data: { mute_ordinary: false } });
}
