/** Tick or untick a Bot: a new member goes last, the others keep their order. */
export function toggleMember(members: number[], id: number): number[] {
  return members.includes(id)
    ? members.filter((m) => m !== id)
    : [...members, id];
}

/** Move the member `id` to the place of member `onto`. */
export function moveMember(
  members: number[],
  id: number,
  onto: number,
): number[] {
  if (id === onto || !members.includes(id) || !members.includes(onto))
    return members;
  const rest = members.filter((m) => m !== id);
  rest.splice(members.indexOf(onto), 0, id);
  return rest;
}
