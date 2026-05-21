type JsonObject = Record<string, unknown>;

const DEFAULT_ENGINE_TIMEOUT_MS = 10_000;

export class EngineNotConfiguredError extends Error {
  readonly code = 'ENGINE_NOT_CONFIGURED';

  constructor(message: string) {
    super(message);
    this.name = 'EngineNotConfiguredError';
  }
}

export class EngineRequestError extends Error {
  readonly code = 'ENGINE_REQUEST_FAILED';
  readonly status?: number;
  readonly details?: unknown;

  constructor(message: string, options: { status?: number; details?: unknown } = {}) {
    super(message);
    this.name = 'EngineRequestError';
    this.status = options.status;
    this.details = options.details;
  }
}

export interface CcvlResolveInput {
  signals: unknown[];
  contentHash: string;
  tenantId?: string;
  subscriptionId?: string;
}

export interface PrismAttestInput {
  entityId: string;
  contentPayload: unknown;
  tenantId?: string;
  subscriptionId?: string;
}

export interface QbftProvisionInput {
  customerId: string;
}

export interface QbftProposeInput {
  dataPayload: unknown;
  tenantId?: string;
  subscriptionId?: string;
}

export interface CcvlEngine {
  resolve(input: CcvlResolveInput): Promise<JsonObject>;
}

export interface PrismEngine {
  attest(input: PrismAttestInput): Promise<JsonObject>;
}

export interface QbftEngine {
  provisionNode(input: QbftProvisionInput): Promise<JsonObject>;
  proposeBlock(input: QbftProposeInput): Promise<JsonObject>;
}

class HttpCcvlEngine implements CcvlEngine {
  constructor(
    private readonly resolveEndpoint: string,
    private readonly timeoutMs: number
  ) {}

  async resolve(input: CcvlResolveInput): Promise<JsonObject> {
    return postJson(this.resolveEndpoint, input, this.timeoutMs);
  }
}

class HttpPrismEngine implements PrismEngine {
  constructor(
    private readonly attestEndpoint: string,
    private readonly timeoutMs: number
  ) {}

  async attest(input: PrismAttestInput): Promise<JsonObject> {
    return postJson(this.attestEndpoint, input, this.timeoutMs);
  }
}

class HttpQbftEngine implements QbftEngine {
  constructor(
    private readonly provisionEndpoint: string,
    private readonly proposeEndpoint: string,
    private readonly timeoutMs: number
  ) {}

  async provisionNode(input: QbftProvisionInput): Promise<JsonObject> {
    return postJson(this.provisionEndpoint, input, this.timeoutMs);
  }

  async proposeBlock(input: QbftProposeInput): Promise<JsonObject> {
    return postJson(this.proposeEndpoint, input, this.timeoutMs);
  }
}

export function createCcvlEngineFromEnv(env: NodeJS.ProcessEnv = process.env): CcvlEngine | null {
  const endpoint = resolveEndpoint(
    env.KAIRON_CCVL_RESOLVE_URL,
    env.KAIRON_CCVL_ENGINE_URL,
    '/resolve'
  );
  if (!endpoint) return null;
  return new HttpCcvlEngine(endpoint, resolveTimeoutMs(env));
}

export function createPrismEngineFromEnv(env: NodeJS.ProcessEnv = process.env): PrismEngine | null {
  const endpoint = resolveEndpoint(
    env.KAIRON_PRISM_ATTEST_URL,
    env.KAIRON_PRISM_ENGINE_URL,
    '/attest'
  );
  if (!endpoint) return null;
  return new HttpPrismEngine(endpoint, resolveTimeoutMs(env));
}

export function createQbftEngineFromEnv(env: NodeJS.ProcessEnv = process.env): QbftEngine | null {
  const provisionEndpoint = resolveEndpoint(
    env.KAIRON_QBFT_PROVISION_URL,
    env.KAIRON_QBFT_ENGINE_URL,
    '/provision-node'
  );
  const proposeEndpoint = resolveEndpoint(
    env.KAIRON_QBFT_PROPOSE_URL,
    env.KAIRON_QBFT_ENGINE_URL,
    '/propose-block'
  );

  if (!provisionEndpoint || !proposeEndpoint) {
    return null;
  }

  return new HttpQbftEngine(
    provisionEndpoint,
    proposeEndpoint,
    resolveTimeoutMs(env)
  );
}

function resolveTimeoutMs(env: NodeJS.ProcessEnv): number {
  const raw = env.KAIRON_ENGINE_TIMEOUT_MS;
  if (!raw) return DEFAULT_ENGINE_TIMEOUT_MS;

  const parsed = Number.parseInt(raw, 10);
  if (Number.isNaN(parsed) || parsed <= 0) {
    return DEFAULT_ENGINE_TIMEOUT_MS;
  }

  return parsed;
}

function resolveEndpoint(explicit: string | undefined, base: string | undefined, path: string): string | null {
  if (explicit && explicit.trim()) {
    return explicit.trim();
  }

  if (!base || !base.trim()) {
    return null;
  }

  return `${base.trim().replace(/\/+$/, '')}${path}`;
}

async function postJson(url: string, payload: unknown, timeoutMs: number): Promise<JsonObject> {
  const controller = new AbortController();
  const timeout = setTimeout(() => controller.abort(), timeoutMs);

  try {
    const response = await fetch(url, {
      method: 'POST',
      headers: {
        'content-type': 'application/json'
      },
      body: JSON.stringify(payload),
      signal: controller.signal
    });

    const responseBody = await parseJsonResponse(response);

    if (!response.ok) {
      throw new EngineRequestError(`Upstream engine request failed with status ${response.status}`, {
        status: response.status,
        details: responseBody
      });
    }

    if (!isJsonObject(responseBody)) {
      throw new EngineRequestError('Upstream engine returned a non-object JSON payload', {
        status: response.status,
        details: responseBody
      });
    }

    return responseBody;
  } catch (error) {
    if (error instanceof EngineRequestError) {
      throw error;
    }

    if (isAbortError(error)) {
      throw new EngineRequestError('Upstream engine request timed out');
    }

    const message = error instanceof Error ? error.message : 'Unknown upstream engine error';
    throw new EngineRequestError(`Upstream engine request failed: ${message}`);
  } finally {
    clearTimeout(timeout);
  }
}

async function parseJsonResponse(response: Response): Promise<unknown> {
  const raw = await response.text();
  if (!raw) return {};

  try {
    return JSON.parse(raw);
  } catch {
    return { raw };
  }
}

function isJsonObject(value: unknown): value is JsonObject {
  return typeof value === 'object' && value !== null && !Array.isArray(value);
}

function isAbortError(error: unknown): boolean {
  return error instanceof DOMException && error.name === 'AbortError';
}
