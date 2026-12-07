import type { AgentConfig } from "../../data/types";
import { officeActions } from "../../store/office";

/** Confirms removing an agent. Their folder stays on the server. */
export function RemoveAgentDialog({ agent, onClose }: { agent: AgentConfig; onClose: () => void }) {
  const remove = () => {
    officeActions.removeAgent(agent.id, { deleteSandbox: false, deleteFolder: false });
    onClose();
  };

  return (
    <div className="fixed inset-0 z-50 grid place-items-center bg-[rgba(36,26,46,0.55)] p-4" role="dialog" aria-modal="true" aria-label={`Remove ${agent.name}`}>
      <div className="panel w-[min(560px,100%)] p-4">
        <h3 className="mb-1 font-display text-[20px] font-semibold">Remove {agent.name} from the team?</h3>
        <p className="mb-3 text-[13px] text-muted">Their session stops, and their unfinished tasks go back to the board. Their folder stays on the server.</p>
        <div className="flex justify-end gap-2">
          <button className="btn" onClick={onClose}>
            Cancel
          </button>
          <button className="btn text-red" onClick={remove}>
            Remove {agent.name}
          </button>
        </div>
      </div>
    </div>
  );
}
