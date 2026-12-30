import { useCallback } from 'react';
import type { GetSessionDetailParams, SessionDetailPage } from '../types';
import type { SessionViewerClient } from '../services/client';
import { useAsyncQuery } from './useAsyncQuery';

export const useSessionDetail = (client: SessionViewerClient, params: GetSessionDetailParams | null) => {
  const sessionId = params?.session_id;
  const offset = params?.offset;
  const limit = params?.limit;
  const key = sessionId ? `${sessionId}:${offset ?? 0}:${limit ?? ''}` : 'none';
  const loadDetail = useCallback((signal: AbortSignal): Promise<SessionDetailPage> => {
    if (!sessionId) return Promise.reject(new Error('A session must be selected.'));
    const requestParams: GetSessionDetailParams = { session_id: sessionId };
    if (offset !== undefined) requestParams.offset = offset;
    if (limit !== undefined) requestParams.limit = limit;
    return client.getSessionDetail(requestParams, signal);
  }, [client, sessionId, offset, limit]);
  return useAsyncQuery<SessionDetailPage>(loadDetail, { enabled: params !== null, dependencies: [key] });
};
