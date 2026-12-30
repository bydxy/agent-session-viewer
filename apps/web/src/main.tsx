import { StrictMode } from 'react';
import { createRoot } from 'react-dom/client';
import { installPlatformRuntime } from '@asv/ui';
import { App } from './App';
import './App.css';

installPlatformRuntime({ theme: 'system' });

const root = document.getElementById('root');
if (!root) throw new Error('Root element is missing');
createRoot(root).render(<StrictMode><App /></StrictMode>);
