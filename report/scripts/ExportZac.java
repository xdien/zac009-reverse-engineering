// Export functions, caller xrefs, instructions, and pseudocode for offline review.
// @category Firmware
import ghidra.app.script.GhidraScript;
import ghidra.app.decompiler.*;
import ghidra.program.model.listing.*;
import ghidra.program.model.symbol.*;
import java.io.*;
import java.nio.file.*;
import java.util.*;

public class ExportZac extends GhidraScript {
    public void run() throws Exception {
        Path out = Paths.get(getScriptArgs()[0]);
        Files.createDirectories(out.resolve("decompiled"));
        DecompInterface d=new DecompInterface();
        d.openProgram(currentProgram);
        try (PrintWriter f=new PrintWriter(out.resolve("ghidra_functions.csv").toFile());
             PrintWriter listing=new PrintWriter(out.resolve("listing.tsv").toFile())) {
            f.println("entry,name,body_bytes,callers,called_functions,decompile_ok");
            listing.println("address\tfunction\tinstruction\treferences");
            FunctionIterator it=currentProgram.getFunctionManager().getFunctions(true);
            while(it.hasNext() && !monitor.isCancelled()) {
                Function fn=it.next();
                TreeSet<String> callers=new TreeSet<>(),callees=new TreeSet<>();
                for(Reference r:getReferencesTo(fn.getEntryPoint())) callers.add(r.getFromAddress().toString());
                for(Function t:fn.getCalledFunctions(monitor)) callees.add(t.getEntryPoint().toString());
                DecompileResults dr=d.decompileFunction(fn,10,monitor);
                boolean ok=dr.decompileCompleted() && dr.getDecompiledFunction()!=null;
                if(ok) Files.writeString(out.resolve("decompiled").resolve(fn.getEntryPoint()+".c"),dr.getDecompiledFunction().getC());
                f.printf("%s,%s,%s,%s,%s,%s%n",fn.getEntryPoint(),fn.getName(),fn.getBody().getNumAddresses(),String.join(" ",callers),String.join(" ",callees),ok);
            }
            InstructionIterator ins=currentProgram.getListing().getInstructions(true);
            while(ins.hasNext()) {
                Instruction i=ins.next();
                Function fn=getFunctionContaining(i.getAddress());
                List<String> refs=new ArrayList<>();
                for(Reference r:i.getReferencesFrom()) refs.add(r.getToAddress()+":"+r.getReferenceType());
                listing.printf("%s\t%s\t%s\t%s%n",i.getAddress(),fn==null?"":fn.getEntryPoint(),i.toString(),String.join(" ",refs));
            }
        } finally { d.dispose(); }
    }
}
