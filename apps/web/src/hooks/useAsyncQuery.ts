import { useCallback, useEffect, useRef, useState } from 'react';
import type { DependencyList } from 'react';
import { RequestSequencer } from '../services/errors';

export interface UseAsyncQueryOptions<T> {
  enabled?: boolean;
  initialData?: T;
  dependencies?: DependencyList;
}

export interface UseAsyncQueryResult<T> {
  data: T | undefined;
  error: unknown;
  loading: boolean;
  refetch: () => void;
}

export const useAsyncQuery = <T>(
  loader: (signal: AbortSignal) => Promise<T>,
  options: UseAsyncQueryOptions<T> = {},
): UseAsyncQueryResult<T> => {
  const sequencer = useRef(new RequestSequencer()).current;
  const loaderRef = useRef(loader);
  loaderRef.current = loader;
  const [data, setData] = useState<T | undefined>(options.initialData);
  const [error, setError] = useState<unknown>(undefined);
  const [loading, setLoading] = useState(options.enabled !== false);
  const [refreshToken, setRefreshToken] = useState(0);
  const enabled = options.enabled !== false;
  const dependencies = options.dependencies ?? [];
  const refetch = useCallback(() => setRefreshToken((value) => value + 1), []);

  useEffect(() => {
    if (!enabled) {
      sequencer.cancel();
      setLoading(false);
      return;
    }
    const { sequence, signal } = sequencer.begin();
    setLoading(true);
    setError(undefined);
    void loaderRef.current(signal).then((result) => {
      if (!sequencer.isCurrent(sequence)) return;
      setData(result);
    }).catch((reason: unknown) => {
      if (!sequencer.isCurrent(sequence)) return;
      setError(reason);
    }).finally(() => {
      if (sequencer.isCurrent(sequence)) setLoading(false);
    });
    return () => sequencer.cancel();
    // The caller controls query identity through dependencies.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [enabled, refreshToken, ...dependencies]);

  return { data, error, loading, refetch };
};
