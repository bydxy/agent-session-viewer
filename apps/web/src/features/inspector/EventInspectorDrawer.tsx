import { Drawer } from '@asv/ui';
import type { CanonicalEvent } from '../../types';
import type { SessionViewerClient } from '../../services/client';
import { EventInspectorPanel } from './EventInspectorPanel';

export interface EventInspectorDrawerProps {
  open: boolean;
  event: CanonicalEvent | null;
  sessionId?: string;
  client: SessionViewerClient;
  onClose: () => void;
  docked?: boolean;
}

export function EventInspectorDrawer({ open, event, sessionId, client, onClose, docked = false }: EventInspectorDrawerProps): React.JSX.Element | null {
  if (!event) return null;
  return <Drawer open={open} title="Event inspector" onClose={onClose} docked={docked}><EventInspectorPanel event={event} {...(sessionId ? { sessionId } : {})} client={client} /></Drawer>;
}

