// Ghidra script (task 5): decompile functions at/containing given addresses.
// args: <outFile> <hexaddr,hexaddr,...> [--even-if-thunk]
//@category T5
import ghidra.app.script.GhidraScript;
import ghidra.app.decompiler.*;
import ghidra.program.model.listing.*;
import ghidra.program.model.address.*;
import java.util.*;
import java.io.*;

public class t5_Decomp extends GhidraScript {
    DecompInterface ifc;
    Set<Long> done = new HashSet<>();
    PrintWriter pw;

    void decomp(Function f, String why) {
        if (f == null) return;
        long ep = f.getEntryPoint().getOffset();
        pw.println("===== FUNCTION " + f.getName() + " @ " + f.getEntryPoint() + " (" + why + ") =====");
        if (!done.add(ep)) { pw.println("/* already decompiled */"); return; }
        try {
            DecompileResults r = ifc.decompileFunction(f, 120, monitor);
            if (r != null && r.decompileCompleted()) pw.println(r.getDecompiledFunction().getC());
            else pw.println("/* decompile failed */");
        } catch (Exception e) { pw.println("/* decompile error " + e + " */"); }
        pw.println();
    }

    @Override
    public void run() throws Exception {
        String out = getScriptArgs()[0];
        String list = getScriptArgs()[1];
        boolean followThunk = getScriptArgs().length > 2 && getScriptArgs()[2].equals("follow");
        ifc = new DecompInterface();
        ifc.openProgram(currentProgram);
        pw = new PrintWriter(new FileWriter(out));
        for (String s : list.split(",")) {
            long a = Long.parseLong(s.trim().replace("0x",""), 16);
            Address ad = toAddr(a);
            Function f = getFunctionAt(ad);
            pw.println("### ADDR " + ad + " funcAt=" + (f != null ? f.getName() : "none")
                       + " funcContaining=" + (getFunctionContaining(ad) != null ? getFunctionContaining(ad).getName() : "none"));
            if (f == null) f = getFunctionContaining(ad);
            if (f != null) decomp(f, "addr");
            if (followThunk) {
                Instruction ins = getInstructionAt(f != null ? f.getEntryPoint() : ad);
                // follow a plain jmp / call thunk chain
                for (int d = 0; d < 3 && ins != null; d++) {
                    String m = ins.getMnemonicString();
                    if ((m.equalsIgnoreCase("JMP") || m.equalsIgnoreCase("CALL")) && ins.getNumOperands() == 1) {
                        Address t = null;
                        try { t = ins.getAddress(0); } catch (Exception e) {}
                        if (t != null) {
                            Function tf = getFunctionAt(t);
                            if (tf == null) tf = getFunctionContaining(t);
                            if (tf != null && (f == null || !tf.getEntryPoint().equals(f.getEntryPoint()))) {
                                decomp(tf, "thunkTargetOf " + f.getName());
                            }
                            ins = getInstructionAt(t);
                            continue;
                        }
                    }
                    break;
                }
            }
        }
        pw.close();
        println("done " + out);
    }
}
