import type { AiSettingsData, Sent, ShownService } from './ai';

export const shown = (part: Partial<ShownService> = {}): ShownService => ({
  id: 'ollama', name: 'Ollama', kind: 'ollama', url: 'http://127.0.0.1:11434', chatModel: 'big', typingModel: 'small',
  keySaved: false, keyEnv: '', longestAnswer: null, context: null, waitSeconds: null, think: false, whileTyping: null, suggests: true,
  host: '127.0.0.1:11434', local: true, key: 'none', keyVariable: '', ...part,
});
export const settings = (part: Partial<AiSettingsData> = {}): AiSettingsData => ({
  enabled: true, active: 'ollama', connections: [shown()], dailyLimit: null, keyStore: 'the Windows Credential Manager', problem: null, ...part,
});
export const sent = (part: Partial<Sent> = {}): Sent => ({
  id: 'x', at: 0, task: 'Question', correction: 0, service: 'Lab', host: 'lab.example.com', url: 'https://lab.example.com/v1/chat/completions', model: 'm',
  local: false, body: { model: 'm', messages: [{ role: 'user', content: 'x = 1\nprint "a\\n"' }] }, leftOut: 0, used: null, ...part,
});
