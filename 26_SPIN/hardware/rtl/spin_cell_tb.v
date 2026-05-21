`timescale 1ns / 1ps

module spin_cell_tb;

    // Parameters
    parameter PHASE_WIDTH = 8;
    parameter AMPLITUDE_WIDTH = 8;

    // Inputs
    reg [PHASE_WIDTH-1:0] input_phase;
    reg [AMPLITUDE_WIDTH-1:0] input_amplitude;
    reg [PHASE_WIDTH-1:0] reference_phase;
    reg reset_n;

    // Outputs
    wire [PHASE_WIDTH-1:0] state_phase;
    wire [AMPLITUDE_WIDTH-1:0] state_amplitude;

    // Instantiate the Unit Under Test (UUT)
    spin_cell #(
        .PHASE_WIDTH(PHASE_WIDTH),
        .AMPLITUDE_WIDTH(AMPLITUDE_WIDTH)
    ) uut (
        .input_phase(input_phase),
        .input_amplitude(input_amplitude),
        .reference_phase(reference_phase),
        .reset_n(reset_n),
        .state_phase(state_phase),
        .state_amplitude(state_amplitude)
    );

    initial begin
        // Initialize Inputs
        input_phase = 0;
        input_amplitude = 0;
        reference_phase = 128; // 180 degrees
        reset_n = 0;

        // Wait 100 ns for global reset to finish
        #100;
        reset_n = 1;
        
        $display("Starting SPIN Cell RTL Testbench...");
        
        // Test 1: No Alignment (Phase 0 vs Ref 128)
        input_phase = 8'd0;
        input_amplitude = 8'd255;
        #10;
        if (state_amplitude == 0)
            $display("✅ Test 1 Passed: No capture at 0 phase");
        else
            $display("❌ Test 1 Failed: Unexpected capture");

        // Test 2: Alignment (Phase 128 vs Ref 128)
        input_phase = 8'd128;
        #10;
        if (state_phase == 128 && state_amplitude == 255)
            $display("✅ Test 2 Passed: Captured state at alignment");
        else
            $display("❌ Test 2 Failed: No capture at 128");

        // Test 3: Circular Wraparound (Phase 255 vs Ref 0)
        reference_phase = 8'd0;
        input_phase = 8'd255;
        input_amplitude = 8'd100;
        #10;
        if (state_phase == 255 && state_amplitude == 100)
            $display("✅ Test 3 Passed: Captured state at wraparound (255 vs 0)");
        else
            $display("❌ Test 3 Failed: Wraparound capture failed");

        $display("SPIN RTL Verification Complete.");
        $finish;
    end
      
endmodule
