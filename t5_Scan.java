// Ghidra script (task 5): find instructions whose operands use given scalar values
// or reference given data addresses. Prints function + ins.
// args: <outFile> scalars=hex,hex,... [addrs=hex,hex,...]
//@category T5
import ghidra.app.script.GhidraScript;
import ghidra.program.model.listing.*;
import ghidra.program.model.address.*;
import ghidra.program.model.scalar.Scalar;
import ghidra.program.model.symbol.*;
import java.util.*;
import java.io.*;

public class t5_Scan extends GhidraScript {
    @Override
    public void run() throws Exception {
        String out = getScriptArgs()[0];
        String[] scal = getScriptArgs().length > 1 ? getScriptArgs()[1].replace("scalars=", "").split(",") : new String[0];
        String[] addrs = getScriptArgs().length > 2 ? getScriptArgs()[2].replace("addrs=", "").split(",") : new String[0];
        Set<Long> wantScal = new TreeSet<>();
        for (String s : scal) if (!s.trim().isEmpty()) wantScal.add(Long.parseLong(s.trim().replace("0x", ""), 16));
        Set<Long> wantAddr = new TreeSet<>();
        for (String s : addrs) if (!s.trim().isEmpty()) wantAddr.add(Long.parseLong(s.trim().replace("0x", ""), 16));
        PrintWriter pw = new PrintWriter(new FileWriter(out));
        FunctionManager fm = currentProgram.getFunctionManager();
        // scalar/immediate scan
        for (Long v : wantScal) {
            pw.println("=== SCALAR 0x" + Long.toHexString(v) + " ===");
            InstructionIterator ii = currentProgram.getListing().getInstructions(true);
            while (ii.hasNext()) {
                Instruction ins = ii.next();
                for (int o = 0; o < ins.getNumOperands(); o++) {
                    Object[] objs = ins.getOpObjects(o);
                    for (Object ob : objs) {
                        long got = -1;
                        boolean match = false;
                        if (ob instanceof Scalar) {
                            Scalar sc = (Scalar) ob;
                            long uv = sc.getUnsignedValue();
                            long sv = sc.getSignedValue();
                            if (uv == v || (sv & 0xffffffffL) == v) match = true;
                        }
                        if (match) {
                            Function f = fm.getFunctionContaining(ins.getAddress());
                            pw.println("  " + ins.getAddress() + " [" + (f != null ? f.getName() + "@" + f.getEntryPoint() : "?") + "] " + ins);
                            break;
                        }
                    }
                }
            }
        }
        // address reference scan
        for (Long a : wantAddr) {
            pw.println("=== ADDR 0x" + Long.toHexString(a) + " ===");
            Address ad = toAddr(a);
            ReferenceIterator it = currentProgram.getReferenceManager().getReferencesTo(ad);
            for (Reference r : it) {
                Address from = r.getFromAddress();
                Instruction ins = getInstructionAt(from);
                Function f = fm.getFunctionContaining(from);
                pw.println("  REF " + from + " [" + (f != null ? f.getName() + "@" + f.getEntryPoint() : "?") + "] type=" + r.getReferenceType() + " " + (ins != null ? ins.toString() : "(data)"));
            }
        }
        pw.close();
        println("t5_Scan done " + out);
    }
}
