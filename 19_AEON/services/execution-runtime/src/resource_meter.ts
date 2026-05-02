/**
 * @aeon/execution-runtime — Resource meter
 *
 * Tracks instruction_units, adapter_calls, execution_time_slice.
 * Deterministic report for EXECUTION_CONFIRMED / ledger.
 */

export interface ExecutionReport {
  decision_id: string;
  contract_id: string;
  instruction_count: number;
  adapter_calls: number;
  resource_units: number;
  time_slice_ms: number;
  success: boolean;
  error_code?: string;
}

export function createResourceMeter(decisionId: string, contractId: string): {
  addInstruction: (units?: number) => void;
  addAdapterCall: () => void;
  getExecutionReport: (success: boolean, errorCode?: string) => ExecutionReport;
  startTimer: () => void;
  stopTimer: () => void;
} {
  let instructionCount = 0;
  let adapterCalls = 0;
  let resourceUnits = 0;
  let startMs = 0;
  let endMs = 0;

  return {
    addInstruction(units = 1) {
      instructionCount += 1;
      resourceUnits += units;
    },
    addAdapterCall() {
      adapterCalls += 1;
      resourceUnits += 10; // fixed cost per adapter call
    },
    startTimer() {
      startMs = Date.now();
    },
    stopTimer() {
      endMs = Date.now();
    },
    getExecutionReport(success: boolean, errorCode?: string): ExecutionReport {
      return {
        decision_id: decisionId,
        contract_id: contractId,
        instruction_count: instructionCount,
        adapter_calls: adapterCalls,
        resource_units: resourceUnits,
        time_slice_ms: endMs > startMs ? endMs - startMs : 0,
        success,
        error_code: errorCode,
      };
    },
  };
}
