/**
 * KAIRON - VS Code Extension Protocol
 * JSON-RPC based interface for IDE integration.
 * Copyright © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED.
 */

export interface VSCodeRequest {
    method: 'room.create' | 'room.connect' | 'engine.profile' | 'state.inspect';
    params: any;
    id: number;
}

export interface VSCodeResponse {
    result?: any;
    error?: { code: number; message: string };
    id: number;
}

export class KaironVSCodeProtocol {
    /**
     * Process a request from the VS Code extension
     */
    async handleRequest(request: VSCodeRequest): Promise<VSCodeResponse> {
        console.log(`[VSCodeProtocol] Received: ${request.method} (${request.id})`);

        try {
            switch (request.method) {
                case 'room.create':
                    return { id: request.id, result: { status: 'ok', roomId: `vscode-${Date.now()}` } };
                case 'engine.profile':
                    return { id: request.id, result: { cpu: '12%', memory: '1.2GB', latency: '4ms' } };
                default:
                    return { id: request.id, error: { code: 404, message: 'Method not found' } };
            }
        } catch (e: any) {
            return { id: request.id, error: { code: 500, message: e.message } };
        }
    }
}
