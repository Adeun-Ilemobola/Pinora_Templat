import { Registration } from "../protocol/registration";

/** True when the registration names a parent module (children are controlled by it). */
export function registrationHasParent(registration: Registration): boolean {
  // ModuleCore::new serializes None as an empty string. Also tolerate older
  // registrations with missing/null parent_id without changing the wire schema.
  return (
    typeof registration.parent_id === "string" &&
    registration.parent_id.length > 0
  );
}
